//! Login with private keys, a password or keyboard-interactive.

mod credentials;
mod key_file;
mod keyboard;
mod keys;
mod password;
#[cfg(test)]
mod tests;

use std::time::Duration;

use russh::client::{AuthResult, Handle, Handler};
use russh::{MethodKind, MethodSet};
use secrecy::SecretString;

use crate::error::SshError;
use crate::hostkey::HostId;
use crate::login::LoginPrompt;
use crate::transport::{Deadline, Incoming};
pub use credentials::AuthMethod;
pub(crate) use credentials::Credentials;

/// How many passwords go to the server in one login, a saved one included. Also how
/// often keyboard-interactive begins again after a refusal.
const MAX_TRIES: usize = 3;

/// Who logs in, and who answers for them.
pub(crate) struct Account<'a> {
    pub(crate) host: HostId,
    pub(crate) user: String,
    pub(crate) prompt: &'a dyn LoginPrompt,
    pub(crate) deadline: &'a Deadline,
    /// For the server. It begins again after each answer of the user.
    pub(crate) limit: Duration,
}

/// Logs in, with as many methods as the server wants.
pub(crate) async fn log_in<H: Handler>(
    server: &mut Handle<H>,
    incoming: Incoming,
    account: Account<'_>,
    credentials: Credentials,
) -> Result<(), SshError> {
    account.deadline.set(account.limit);
    let mut login = Login {
        server,
        incoming,
        account,
        password: None,
        passwords_sent: 0,
        password_refused: false,
        saved_was_last: false,
    };
    match credentials {
        Credentials::Password(password) => {
            login.password = password;
            // Ask for the methods first: a saved password goes out only once, so it
            // must not be spent on a method that the server does not have.
            let user = login.account.user.clone();
            let first = login.server.authenticate_none(user).await.map_err(lost)?;
            match login.check(first)? {
                Step::Done => Ok(()),
                Step::Refused(methods) => login.with_answers(methods, false).await,
                Step::GoOn(methods) => login.with_answers(methods, true).await,
            }
        }
        Credentials::Keys { keys, unusable } => match login.with_keys(keys).await? {
            Step::Done => Ok(()),
            // The reason can be the file that gave no key.
            Step::Refused(_) => Err(unusable.unwrap_or(SshError::AuthFailed)),
            Step::GoOn(methods) => login.with_answers(methods, true).await,
        },
    }
}

struct Login<'a, H: Handler> {
    server: &'a mut Handle<H>,
    incoming: Incoming,
    account: Account<'a>,
    /// The saved password until it is sent.
    password: Option<SecretString>,
    passwords_sent: usize,
    /// The last password was wrong.
    password_refused: bool,
    /// The last password was the saved one.
    saved_was_last: bool,
}

/// What the server says to one method, and the methods it takes next.
enum Step {
    Done,
    Refused(MethodSet),
    /// Right so far, but the server wants more.
    GoOn(MethodSet),
}

impl<H: Handler> Login<'_, H> {
    fn check(&self, result: AuthResult) -> Result<Step, SshError> {
        match result {
            AuthResult::Success => Ok(Step::Done),
            AuthResult::Failure {
                remaining_methods,
                partial_success,
            } => self.next_step(remaining_methods, partial_success),
        }
    }

    fn next_step(&self, methods: MethodSet, partial_success: bool) -> Result<Step, SshError> {
        if partial_success {
            Ok(Step::GoOn(methods))
        } else if methods.is_empty() && self.server.is_closed() {
            // This is how russh reports a connection that broke during the login.
            Err(SshError::ConnectionLost)
        } else {
            Ok(Step::Refused(methods))
        }
    }

    /// Goes on with a password or keyboard-interactive until the server is content.
    /// `accepted`: it has taken something already.
    async fn with_answers(
        &mut self,
        mut methods: MethodSet,
        mut accepted: bool,
    ) -> Result<(), SshError> {
        let mut password_method_refused = false;
        let mut exchanges = 0;
        loop {
            let may_send = self.passwords_sent < MAX_TRIES;
            // A code after the last password is still possible.
            let can_answer = methods.contains(&MethodKind::KeyboardInteractive)
                && exchanges < MAX_TRIES
                && (may_send || accepted);
            let can_send = methods.contains(&MethodKind::Password) && may_send;
            // Some servers offer both, but take a password only together with a code:
            // then the other method has to be tried after a refusal.
            let step = if can_send && !(password_method_refused && can_answer) {
                let step = self.send_password().await?;
                password_method_refused = matches!(step, Step::Refused(_));
                step
            } else if can_answer {
                exchanges += 1;
                self.keyboard_interactive().await?
            } else {
                let known = [MethodKind::Password, MethodKind::KeyboardInteractive];
                return Err(
                    match accepted && !known.iter().any(|kind| methods.contains(kind)) {
                        true => SshError::UnsupportedMethod,
                        false => SshError::AuthFailed,
                    },
                );
            };
            methods = match step {
                Step::Done => return Ok(()),
                Step::Refused(methods) => methods,
                Step::GoOn(methods) => {
                    accepted = true;
                    password_method_refused = false;
                    exchanges = 0;
                    methods
                }
            };
        }
    }
}

fn lost(error: russh::Error) -> SshError {
    SshError::protocol(&error)
}
