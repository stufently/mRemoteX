//! Which agent is in a pane, and what it has reported.

use std::collections::{BTreeMap, BTreeSet};

use mrx_agent::hook::value::{self, Value};
use mrx_agent::{Raw, Reason, Source, Status};
use mrx_core::Agent;

use super::panes::{Pane, Program};
use crate::mark::number;

/// Of the terminals of programs, in the numbers of Linux.
const PTS_MAJOR: u32 = 136;
/// tmux cuts it already, but this program does not have to believe that.
const MAX_MESSAGE: usize = 300;
/// tmux 3.9 keeps what a program has reported also after its end. A shell in the foreground
/// means that it is gone.
const SHELLS: [&str; 14] = [
    "ash", "bash", "busybox", "csh", "dash", "elvish", "fish", "ksh", "mksh", "nu", "pwsh", "sh",
    "tcsh", "zsh",
];

/// What hooks have left on the panes, by the number of the pane. A line that makes no sense and
/// one for an unknown pane change nothing: a pane can come and go between two calls of tmux.
#[derive(Default)]
pub(super) struct Statuses {
    hooks: BTreeMap<u32, Hook>,
    /// Where node runs qwen.
    qwen: BTreeSet<u32>,
}

/// A report whose process is alive.
struct Hook {
    value: Value,
    /// The number of its terminal.
    terminal: u32,
}

impl Statuses {
    /// `<pane>:<value of the option>:<state>:<terminal>:<start>`, the last three of the process
    /// that has the number now.
    pub fn hook(&mut self, text: &str) {
        if let Some((pane, hook)) = hook(text) {
            self.hooks.insert(pane, hook);
        }
    }

    pub fn qwen(&mut self, text: &str) {
        self.qwen.extend(number::<u32>(text));
    }

    /// The agent without a report is one that is only seen in the foreground.
    pub fn of(&self, pane: &Pane) -> (Option<Agent>, Option<Raw>) {
        if pane.dead {
            return (None, None);
        }
        let running = match pane.command {
            "claude" => Some(Agent::Claude),
            "codex" => Some(Agent::Codex),
            "agy" => Some(Agent::Antigravity),
            "qwen" => Some(Agent::Qwen),
            _ => self.qwen.contains(&pane.pane).then_some(Agent::Qwen),
        };
        if !SHELLS.contains(&pane.command)
            && let Some((agent, raw)) = told(&pane.program, running)
        {
            return (Some(agent), Some(raw));
        }
        // An option of the window counts for all its panes, and a program can write anything.
        let hook = self.hooks.get(&pane.pane);
        let hook = hook.filter(|hook| Some(hook.terminal) == terminal(pane.terminal));
        match hook.map(|hook| &hook.value) {
            Some(Value {
                agent,
                raw: Some(raw),
                ..
            }) => (Some(*agent), Some(raw.clone())),
            _ => (running, None),
        }
    }
}

/// None: the process has ended, or its number belongs to another one.
fn hook(text: &str) -> Option<(u32, Hook)> {
    let (pane, rest) = text.split_once(':')?;
    let mut end = rest.rsplitn(4, ':');
    let (start, terminal, state) = (end.next()?, end.next()?, end.next()?);
    let value = value::parse(end.next()?)?;
    // A zombie still has its number and its start.
    let is_alive = !matches!(state, "" | "Z" | "X" | "x");
    let is_same = is_alive && number(start) == Some(value.start);
    let hook = Hook {
        value,
        terminal: pts(number(terminal)?)?,
    };
    is_same.then_some((number(pane)?, hook))
}

/// The number of the terminal in `/proc/<process>/stat`, as proc(5) has it: the lower part of it
/// is in the bits 0 to 7 and 20 to 31. None: no terminal, or of another kind.
fn pts(device: u32) -> Option<u32> {
    let major = (device >> 8) & 0xfff;
    (major == PTS_MAJOR).then_some((device & 0xff) | ((device >> 12) & 0xf_ff00))
}

/// The same number in the name that tmux has.
fn terminal(name: &str) -> Option<u32> {
    number(name.strip_prefix("/dev/pts/")?)
}

/// None: nothing, or not from an agent that this program knows.
fn told(program: &Program, running: Option<Agent>) -> Option<(Agent, Raw)> {
    let agent = match program.name {
        "claude-code" => Agent::Claude,
        "codex" => Agent::Codex,
        "antigravity" => Agent::Antigravity,
        "qwen-code" => Agent::Qwen,
        "" => running?,
        _ => return None,
    };
    let status = match program.state {
        "idle" => Status::Idle,
        "working" => Status::Working,
        "done" => Status::Done,
        "error" => Status::Error,
        "blocked" => Status::NeedsInput(match program.kind {
            "permission" => Some(Reason::Permission),
            "question" => Some(Reason::Question),
            "auth" => Some(Reason::Auth),
            _ => None,
        }),
        _ => return None,
    };
    let message: String = program.message.chars().take(MAX_MESSAGE).collect();
    let raw = Raw {
        source: Source::Tmux,
        status,
        maybe: false,
        stamp: None,
        message: Some(message).filter(|message| !message.is_empty()),
    };
    Some((agent, raw))
}
