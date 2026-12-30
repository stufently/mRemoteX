//! The option `@mremotex_status` that a hook sets on the pane of its agent.

use mrx_core::Agent;

use crate::{Raw, Reason, Source, Stamp, Status};

/// Anything in the pane can set the option, so nobody knows yet whether the process is there, is
/// the same one and belongs to the pane.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Value {
    pub agent: Agent,
    /// None: the agent has said that it ends.
    pub raw: Option<Raw>,
    pub pid: u32,
    /// Of the process, in ticks since the start of the system, as `/proc` has it. The number of a
    /// process is given again, but not with the same start.
    pub start: u64,
}

const AGENTS: [Agent; 5] = [
    Agent::Claude,
    Agent::Codex,
    Agent::Antigravity,
    Agent::Qwen,
    Agent::OpenCode,
];

/// What the script is told and writes.
pub(super) fn name(agent: Agent) -> &'static str {
    match agent {
        Agent::Claude => "claude",
        Agent::Codex => "codex",
        Agent::Antigravity => "antigravity",
        Agent::Qwen => "qwen",
        Agent::OpenCode => "opencode",
    }
}

/// Reads `1:<stamp>:<agent>:<state>:<reason>:<process>:<start>`. None: not written by a hook of
/// this version.
pub fn parse(text: &str) -> Option<Value> {
    let fields: Vec<_> = text.split(':').collect();
    let ["1", stamp, agent, state, reason, pid, start] = fields[..] else {
        return None;
    };
    let stamp = Stamp::new(stamp)?;
    let agent = AGENTS.into_iter().find(|known| name(*known) == agent)?;
    let status = match (state, reason) {
        ("gone", "none") => None,
        ("idle", "none") => Some(Status::Idle),
        ("working", "none" | "background") => Some(Status::Working),
        ("done", "none") => Some(Status::Done),
        ("error", "none") => Some(Status::Error),
        ("blocked", "none" | "maybe") => Some(Status::NeedsInput(None)),
        ("blocked", "permission") => Some(Status::NeedsInput(Some(Reason::Permission))),
        ("blocked", "question") => Some(Status::NeedsInput(Some(Reason::Question))),
        _ => return None,
    };
    let raw = status.map(|status| Raw {
        source: Source::Hook,
        status,
        maybe: reason == "maybe",
        stamp: Some(stamp),
        message: None,
    });
    Some(Value {
        agent,
        raw,
        pid: number(pid)?,
        start: number(start)?,
    })
}

/// Only digits: `parse` alone would also take a plus.
fn number<T: std::str::FromStr>(text: &str) -> Option<T> {
    let digits = text.bytes().all(|byte| byte.is_ascii_digit());
    digits.then(|| text.parse().ok())?
}
