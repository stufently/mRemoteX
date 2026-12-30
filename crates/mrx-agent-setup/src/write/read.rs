//! What has become of the files.

use mrx_core::Agent;
use mrx_tmux::Mark;

use super::Step;
use crate::edit::{self, Setup};
use crate::find::{Content, Found};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Written {
    Done,
    /// The file is another one than the person has seen. It stays.
    Changed,
    /// The file stays: no right to write, no room, or a program is missing.
    Failed,
    /// Another window or another computer writes on this server now. Nothing has happened.
    Busy,
    /// Nobody knows. `check` tells it.
    Unknown,
}

/// The answer of the script, for each step.
pub fn read(steps: &[Step], mark: &Mark, stdout: &[u8]) -> Vec<(Agent, Written)> {
    let text = String::from_utf8_lossy(stdout);
    let mut parts = text.split(mark.as_str());
    let has_begun = parts.any(|part| part == "BEGIN\n");
    let parts: Vec<_> = parts.collect();
    let is_whole = has_begun && parts.last() == Some(&"END\n");
    let is_busy = parts.contains(&"BUSY\n");
    let written = |index: usize| {
        let start = format!("W{index}:");
        let mut answers = parts.iter().filter_map(|part| part.strip_prefix(&*start));
        match answers.next() {
            Some("DONE\n") => Written::Done,
            Some("CHANGED\n") => Written::Changed,
            Some("FAILED\n") => Written::Failed,
            _ if is_busy => Written::Busy,
            // It did not even begin with the steps.
            _ if is_whole => Written::Failed,
            _ => Written::Unknown,
        }
    };
    let steps = steps.iter().enumerate();
    steps
        .map(|(index, step)| (step.agent, written(index)))
        .collect()
}

/// The same from the files themselves, found anew. An agent can have written its settings again
/// since then, with our entries in them.
pub fn check(steps: &[Step], found: &Found) -> Vec<(Agent, Written)> {
    let written = |step: &Step| {
        let mut agents = found.agents.iter();
        let same = agents.find(|found| found.agent == step.agent && found.file.path == step.path);
        // A link leads to another file now, and nobody has looked at the one that was agreed to.
        if same.is_some_and(|found| found.file.real != step.real) {
            return Written::Changed;
        }
        let now = match same.map(|found| &found.file.content) {
            Some(Content::Text(text)) => Some(text.as_slice()),
            Some(Content::Missing | Content::Shared(_)) => None,
            _ => return Written::Unknown,
        };
        let new = step.new.as_ref().map(|text| text.as_slice());
        let old = step.old.as_ref().map(|text| text.as_slice());
        let state = |text: Option<&[u8]>| edit::plan(step.agent, text).map(|change| change.state);
        let wanted = match state(new) {
            Ok(Setup::SetUp) => Setup::SetUp,
            _ => Setup::NotSetUp,
        };
        if now == new || state(now) == Ok(wanted) {
            Written::Done
        } else if now == old {
            Written::Failed
        } else {
            Written::Changed
        }
    };
    let steps = steps.iter();
    steps.map(|step| (step.agent, written(step))).collect()
}
