//! Keyboard-interactive: the server asks questions, as many as it likes.

use russh::client::{Handler, KeyboardInteractiveAuthResponse as Response, Prompt};
use secrecy::{ExposeSecret, SecretString};

use super::password::Russh;
use super::{Login, Step, lost};
use crate::error::SshError;
use crate::login::{LoginQuestion, ServerPrompt};
use crate::visible::printable;

/// How many answers the server may want at once.
const MAX_PROMPTS: usize = 10;
/// The longest text of the server in a question, in characters.
const MAX_TEXT: usize = 500;

impl<H: Handler> Login<'_, H> {
    /// One exchange, from the start to the verdict of the server.
    pub(super) async fn keyboard_interactive(&mut self) -> Result<Step, SshError> {
        let user = self.account.user.clone();
        let start = self
            .server
            .authenticate_keyboard_interactive_start(user, None);
        let mut response = start.await.map_err(lost)?;
        let mut password_sent = false;
        loop {
            let (name, instructions, prompts) = match response {
                Response::Success => return Ok(Step::Done),
                Response::Failure {
                    remaining_methods,
                    partial_success,
                } => {
                    let step = self.next_step(remaining_methods, partial_success)?;
                    if password_sent {
                        self.password_was(&step);
                    }
                    return Ok(step);
                }
                Response::InfoRequest {
                    name,
                    instructions,
                    prompts,
                } => (name, instructions, prompts),
            };
            if prompts.len() > MAX_PROMPTS {
                let reason = "the server asks too many questions at once";
                return Err(SshError::Protocol(reason.to_owned()));
            }
            let answers = match prompts.as_slice() {
                // Only a message. It is confirmed.
                [] => Vec::new(),
                [prompt] if asks_for_password(prompt) => {
                    if password_sent {
                        // The same question again can mean something else. The user
                        // sees what the server writes, and decides.
                        self.refuse_password();
                        self.count_password()?;
                        self.saved_was_last = false;
                        self.ask_for_server(&name, &instructions, &prompts).await?
                    } else {
                        password_sent = true;
                        vec![self.next_password(Russh::WaitsForAnswers).await?]
                    }
                }
                prompts => {
                    if prompts.iter().any(asks_for_password) {
                        // The user types the password here. The saved one must not
                        // follow in this login.
                        self.count_password()?;
                        self.password = None;
                        if password_sent {
                            self.refuse_password();
                        }
                        (password_sent, self.saved_was_last) = (true, false);
                    }
                    self.ask_for_server(&name, &instructions, prompts).await?
                }
            };
            // russh takes plain strings and does not wipe them.
            let answers = answers
                .iter()
                .map(|answer| answer.expose_secret().to_owned())
                .collect();
            let next = self
                .server
                .authenticate_keyboard_interactive_respond(answers);
            response = next.await.map_err(lost)?;
        }
    }

    async fn ask_for_server(
        &mut self,
        name: &str,
        instructions: &str,
        prompts: &[Prompt],
    ) -> Result<Vec<SecretString>, SshError> {
        let question = LoginQuestion::Server {
            host: self.account.host.clone(),
            name: printable(name, MAX_TEXT),
            instructions: printable(instructions, MAX_TEXT),
            prompts: prompts
                .iter()
                .map(|prompt| ServerPrompt {
                    text: printable(&prompt.prompt, MAX_TEXT),
                    echo: prompt.echo,
                })
                .collect(),
        };
        self.ask(question, prompts.len(), Russh::WaitsForAnswers)
            .await
    }
}

fn asks_for_password(prompt: &Prompt) -> bool {
    !prompt.echo && is_password_prompt(&prompt.prompt)
}

/// Is this a question for the password of the account? A one-time code or a new
/// password must not be answered with it, so only known texts count.
pub(super) fn is_password_prompt(prompt: &str) -> bool {
    let prompt = prompt.trim().to_lowercase();
    let prompt = prompt.strip_suffix(':').unwrap_or(&prompt);
    let is_account =
        |text: &str| text.contains('@') && !text.contains(|c: char| c.is_whitespace() || c == ':');
    matches!(prompt, "password" | "пароль")
        // OpenSSH.
        || prompt.strip_suffix("'s password").is_some_and(is_account)
        // PAM of FreeBSD.
        || prompt.strip_prefix("password for ").is_some_and(is_account)
}
