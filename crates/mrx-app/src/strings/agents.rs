//! What agents are doing.

use std::time::{Duration, UNIX_EPOCH};

use mrx_agent::{Reason, Status};
use mrx_core::Agent;

use super::{agents_wait, and_more};
use crate::system::local_time;
use crate::visible::short_text;

/// How many agents a hint names.
const NAMED: usize = 10;

pub const NEXT_AGENT: &str = "Next waiting agent";
pub const NO_AGENT_WAITS: &str = "No agent is waiting for you.";
pub const GO_TO_AGENT: &str = "Go to this agent?";
pub const OTHERS_SEE_SESSION: &str =
    "Other people see this session. Switch it to this agent for them, too?";
pub const SWITCH_FOR_ALL: &str = "Switch";
pub const AGENT_PANE_GONE: &str = "The pane of the agent is not there any more.";
pub const AGENT_NOT_SHOWN: &str = "The pane of the agent was not shown: the server did not do it.";

pub fn agent_name(agent: Agent) -> &'static str {
    match agent {
        Agent::Claude => "Claude",
        Agent::Codex => "Codex",
        Agent::Antigravity => "Antigravity",
        Agent::Qwen => "Qwen",
        Agent::OpenCode => "OpenCode",
    }
}

fn status(status: Status, guess: bool) -> &'static str {
    match (status, guess) {
        (Status::NeedsInput(_), true) => "maybe waiting",
        (Status::NeedsInput(None), false) => "needs your answer",
        (Status::NeedsInput(Some(Reason::Permission)), false) => "needs your answer (permission)",
        (Status::NeedsInput(Some(Reason::Question)), false) => "needs your answer (question)",
        (Status::NeedsInput(Some(Reason::Auth)), false) => "needs your answer (login)",
        (Status::Error, false) => "stopped by an error",
        (Status::Error, true) => "maybe stopped by an error",
        (Status::Working, false) => "working",
        (Status::Working, true) => "maybe working",
        (Status::Done, false) => "done",
        (Status::Done, true) => "maybe done",
        (Status::Idle, false) => "idle",
        (Status::Idle, true) => "maybe idle",
        (Status::Unknown, _) => "status unknown",
    }
}

pub fn agent_is(agent: Agent, now: Status, guess: bool) -> String {
    format!("{}: {}", agent_name(agent), status(now, guess))
}

/// The most important status of several.
pub fn agents_are(now: Status, guess: bool) -> String {
    format!("agents: {}", status(now, guess))
}

/// A title can come from a program on a server.
pub fn agent_in_tab(agent: Agent, title: &str) -> String {
    format!("{} in tab \"{}\"", agent_name(agent), short_text(title))
}

pub fn agent_in_session(agent: Agent, session: &str, server: &str) -> String {
    let (agent, session) = (agent_name(agent), short_text(session));
    format!("{agent} in session \"{session}\" on {}", short_text(server))
}

/// The places of agents under a line of text.
pub fn in_lines(text: &str, places: &[String]) -> String {
    let mut lines = vec![text.to_owned()];
    lines.extend(places.iter().take(NAMED).cloned());
    if places.len() > NAMED {
        lines.push(and_more(places.len() - NAMED));
    }
    lines.join("\n")
}

/// On the button over the tabs, also for a screen reader.
pub fn who_waits(places: &[String]) -> String {
    let count = agents_wait(places.len());
    in_lines(&format!("{count} (Ctrl+Shift+J)"), places)
}

/// `since_1970` is by the clock of the server.
pub fn agent_ended(text: &str, since_1970: Duration) -> String {
    let time = local_time(UNIX_EPOCH + since_1970);
    format!("{text}, finished {time}")
}

/// A row under a session, with the numbers and the name that tmux shows. The name of the window is
/// safe to show.
pub fn agent_in_pane(agent: &str, window: u32, name: &str, pane: u32) -> String {
    match name {
        "" => format!("{agent}, window {window}, pane {pane}"),
        name => format!("{agent}, window {window}:{name}, pane {pane}"),
    }
}
