//! What was typed into the window for a new session.

use std::fmt;

use mrx_core::Agent;
use mrx_tmux::create::CreateProblem;

#[derive(Clone, Default)]
pub struct Filled {
    pub name: String,
    /// Empty: the home folder.
    pub folder: String,
    /// None: only the shell.
    pub run: Option<Agent>,
    /// Why there is no such session yet.
    pub problem: Option<CreateProblem>,
}

/// Without the texts.
impl fmt::Debug for Filled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Filled")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_shows_nothing_that_was_typed() {
        let filled = Filled {
            name: "hunter2".into(),
            folder: "hunter2".into(),
            run: Some(Agent::Claude),
            problem: Some(CreateProblem::Refused("hunter2".into())),
        };
        let text = format!("{filled:?} {:?}", filled.problem);
        assert!(!text.contains("hunter2"), "{text}");
    }
}
