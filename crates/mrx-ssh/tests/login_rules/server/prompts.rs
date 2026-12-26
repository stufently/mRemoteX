//! What the server asks in keyboard-interactive.

use std::borrow::Cow;

use russh::server::Auth;

use super::{Behavior, Server};

/// Clears the screen and turns the writing direction around.
pub const HOSTILE: &str = "bank\x1b[2J\r\n\u{202e}txet\u{200b}";

impl Server {
    pub(super) fn next_prompt(&mut self) -> Auth {
        let prompts = match self.behavior {
            Behavior::Asks(prompts)
            | Behavior::PasswordIsHalf(prompts)
            | Behavior::PasswordNeverAlone(prompts) => prompts,
            Behavior::AsksAtOnce(prompts) if self.prompts_sent == 0 => {
                self.prompts_sent = 1;
                let prompts: Vec<_> = prompts
                    .iter()
                    .map(|prompt| (Cow::Borrowed(prompt.0), prompt.1))
                    .collect();
                return Auth::Partial {
                    name: HOSTILE.into(),
                    instructions: HOSTILE.repeat(100).into(),
                    prompts: prompts.into(),
                };
            }
            Behavior::AsksAtOnce(_) => return Auth::Accept,
            Behavior::StallsAfterCode => &[("Code: ", false)],
            _ => return Auth::reject(),
        };
        let Some(prompt) = prompts.get(self.prompts_sent) else {
            return Auth::Accept;
        };
        self.prompts_sent += 1;
        let prompts = if prompt.0.is_empty() {
            Vec::new()
        } else {
            vec![(Cow::Borrowed(prompt.0), prompt.1)]
        };
        Auth::Partial {
            name: "".into(),
            instructions: "".into(),
            prompts: prompts.into(),
        }
    }
}
