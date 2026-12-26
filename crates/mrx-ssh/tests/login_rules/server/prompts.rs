//! What the server asks in keyboard-interactive.

use std::borrow::Cow;

use russh::server::Auth;

use super::{Behavior, Round, Server};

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
                return ask(HOSTILE, HOSTILE.repeat(100), prompts);
            }
            Behavior::AsksAtOnce(_) => return Auth::Accept,
            Behavior::AsksInGroups(rounds) => {
                let round = rounds.get(self.prompts_sent);
                self.prompts_sent += 1;
                return match round {
                    Some(Round::Ask(prompts)) => ask("", String::new(), prompts),
                    Some(Round::Refuse) => Auth::reject(),
                    None => Auth::Accept,
                };
            }
            Behavior::StallsAfterCode => &[("Code: ", false)],
            _ => return Auth::reject(),
        };
        let Some(prompt) = prompts.get(self.prompts_sent) else {
            return Auth::Accept;
        };
        self.prompts_sent += 1;
        match prompt.0.is_empty() {
            true => ask("", String::new(), &[]),
            false => ask("", String::new(), &[*prompt]),
        }
    }
}

fn ask(name: &'static str, instructions: String, prompts: &[(&'static str, bool)]) -> Auth {
    let prompts: Vec<_> = prompts
        .iter()
        .map(|prompt| (Cow::Borrowed(prompt.0), prompt.1))
        .collect();
    Auth::Partial {
        name: name.into(),
        instructions: instructions.into(),
        prompts: prompts.into(),
    }
}
