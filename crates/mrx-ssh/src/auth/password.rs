//! The password: the saved one, or the one that the user types.

use russh::client::Handler;
use secrecy::{ExposeSecret, SecretString};

use super::{Login, MAX_TRIES, Step, lost};
use crate::error::SshError;
use crate::login::{LoginQuestion, Refused, ask, one};

impl<H: Handler> Login<'_, H> {
    pub(super) async fn send_password(&mut self) -> Result<Step, SshError> {
        let password = self.next_password(Russh::Reads).await?;
        let user = self.account.user.clone();
        let result = self
            .server
            .authenticate_password(user, password.expose_secret())
            .await;
        let step = self.check(result.map_err(lost)?)?;
        self.password_was(&step);
        Ok(step)
    }

    /// Notes what the server says to the last password.
    pub(super) fn password_was(&mut self, step: &Step) {
        self.password_refused = matches!(step, Step::Refused(_));
        if self.password_refused {
            self.refuse_password();
        }
    }

    pub(super) fn refuse_password(&self) {
        let saved = self.saved_was_last;
        self.account.prompt.refused(Refused::Password { saved });
    }

    /// The saved password if it has not been sent yet and still may go out. Otherwise the user is
    /// asked.
    pub(super) async fn next_password(&mut self, russh: Russh) -> Result<SecretString, SshError> {
        self.count_password()?;
        let saved = self.password.take();
        let saved = saved.filter(|_| self.account.prompt.may_send_saved());
        self.saved_was_last = saved.is_some();
        match saved {
            Some(password) => Ok(password),
            None => {
                let question = LoginQuestion::Password {
                    host: self.account.host.clone(),
                    user: self.account.user.clone(),
                    retry: self.password_refused,
                };
                one(self.ask(question, 1, russh).await?)
            }
        }
    }

    /// Before each password that goes to the server.
    pub(super) fn count_password(&mut self) -> Result<(), SshError> {
        if self.passwords_sent >= MAX_TRIES {
            return Err(SshError::AuthFailed);
        }
        self.passwords_sent += 1;
        Ok(())
    }

    /// The user may think for any time, but not longer than the server waits.
    pub(super) async fn ask(
        &mut self,
        question: LoginQuestion,
        count: usize,
        russh: Russh,
    ) -> Result<Vec<SecretString>, SshError> {
        let Self {
            server,
            incoming,
            account,
            ..
        } = self;
        account.deadline.clear();
        let gone = async {
            match russh {
                Russh::Reads => {
                    let _ = (&mut **server).await;
                }
                Russh::WaitsForAnswers => incoming.ended().await,
            }
        };
        let answers = ask(account.prompt, question, count, gone).await?;
        account.deadline.set(account.limit);
        Ok(answers)
    }
}

/// What the connection task of russh does while the user thinks.
#[derive(Clone, Copy)]
pub(super) enum Russh {
    /// It ends when the server leaves.
    Reads,
    /// After a question of the server it waits for the answers and reads nothing.
    WaitsForAnswers,
}
