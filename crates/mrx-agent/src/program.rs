//! What programs tell their terminal about themselves: the Program Status Protocol, OSC 7501.
//!
//! Everything here comes from a server. The message can have the text of a command, so nothing with
//! it has a `Debug`.

mod records;
mod report;

use mrx_core::Agent;

pub use records::Records;
pub use report::{Report, parse};

/// Bytes of a whole sequence, from its ESC to its end. Of a longer one nothing counts.
pub const MAX_SEQUENCE: usize = 4096;

/// The answer to a program that asks whether the terminal understands the reports.
pub const ANSWER: &str = "\x1b]7501;?:states=idle,working,done,blocked,error\
    :kinds=permission,question,auth\x1b\\";

/// What the terminal has found in the output.
#[derive(Clone, PartialEq, Eq)]
pub enum ProgramEvent {
    /// The text of a report after `7501;`, as it has come.
    Report(Vec<u8>),
    /// The prompt of a shell, OSC 133;A, or a full reset of the terminal, ESC c: nothing that
    /// programs have said before counts any more.
    Prompt,
    /// A program has left the alternate screen (CSI ? 1049 l). The terminal can be on the ordinary one
    /// already, after an editor that ran inside of the program.
    ScreenLeft,
}

/// The agent that calls itself so in its reports, if it is one of version 1. tmux passes the name
/// on as it is.
pub fn agent(app: &str) -> Option<Agent> {
    match app {
        "claude-code" => Some(Agent::Claude),
        "codex" => Some(Agent::Codex),
        "antigravity" => Some(Agent::Antigravity),
        "qwen-code" => Some(Agent::Qwen),
        "opencode" => Some(Agent::OpenCode),
        _ => None,
    }
}
