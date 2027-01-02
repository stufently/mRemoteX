//! Who is in a pane.

use std::fmt;

use mrx_agent::Status;
use mrx_agent::hook::value::{self, Value};
use mrx_core::Agent;

use super::{GUARDS, Pane, WHO};
use crate::mark::number;

/// The agent in a pane and its last report, as the server tells it. The same text means the same
/// process, and the same question as far as the agent tells its questions apart.
#[derive(Clone, PartialEq, Eq)]
pub struct Who {
    /// Only what a hook can write, so it can stand in a script.
    text: String,
    has_process: bool,
    /// tmux 3.9 knows itself that the program waits.
    is_blocked: bool,
    hook: Option<Value>,
    /// The values of `WHO`.
    values: Vec<String>,
}

impl Who {
    /// None: another pane, or a text that no hook writes.
    pub(super) fn read(text: &str, pane: &Pane) -> Option<Self> {
        let is_known = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || ":%/".contains(c);
        if !text.chars().all(is_known) {
            return None;
        }
        let [who, process, start] = text.split('/').collect::<Vec<_>>()[..] else {
            return None;
        };
        let values: Vec<_> = who.splitn(WHO.len(), ':').map(str::to_owned).collect();
        let [pid, server_start, id, _, state, _, option] = &values[..] else {
            return None;
        };
        let is_here = number(pid) == Some(pane.server_pid)
            && number(server_start) == Some(pane.server_start)
            && *id == pane.target();
        let (_, process_start) = process.split_once(':')?;
        let hook = value::parse(option).filter(|hook| number(start) == Some(hook.start));
        let is_blocked = state == "blocked";
        is_here.then(|| Self {
            text: text.to_owned(),
            has_process: !process_start.is_empty(),
            is_blocked,
            hook,
            values,
        })
    }

    /// Whether this agent says that it waits for a person. Without a process nobody could tell it
    /// from another one later.
    pub fn asks(&self, agent: Agent) -> bool {
        let hook = self.hook.as_ref().filter(|hook| hook.agent == agent);
        let raw = hook.and_then(|hook| hook.raw.as_ref());
        let is_sure =
            raw.is_some_and(|raw| matches!(raw.status, Status::NeedsInput(_)) && !raw.maybe);
        self.has_process && (is_sure || self.is_blocked)
    }

    pub(super) fn as_str(&self) -> &str {
        &self.text
    }

    /// A format of tmux that is true as long as this is in the pane, and a key gets to it.
    pub(super) fn condition(&self) -> String {
        let guards = GUARDS.iter().map(|name| (*name, "0"));
        let values = self.values.iter().map(String::as_str);
        let all = guards.chain(WHO.into_iter().zip(values));
        let mut all: Vec<_> = all
            .map(|(name, value)| format!("#{{==:#{{{name}}},{value}}}"))
            .collect();
        // In pairs: tmux 3.0 gives up after ten of them inside of each other.
        while all.len() > 1 {
            let pairs = all.chunks(2).map(|pair| match pair {
                [one, other] => format!("#{{&&:{one},{other}}}"),
                _ => pair.concat(),
            });
            all = pairs.collect();
        }
        all.concat()
    }
}

impl fmt::Debug for Who {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Who")
    }
}
