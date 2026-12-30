//! Writes what a person has agreed to.

mod read;
mod script;

use std::fmt;

use mrx_core::Agent;
use zeroize::Zeroizing;

use crate::Goal;
use crate::edit::{self, Setup};
use crate::find::{Content, Found, FoundAgent, Place, ScriptFound};

pub use read::{Written, check, read};
pub use script::script;

/// What stands before the date in the name of the copy that stays next to each changed file.
pub const COPY: &str = ".mremotex-";

type Text = Zeroizing<Vec<u8>>;

/// The change of one file, from the text that a person has seen the row for.
pub struct Step {
    pub agent: Agent,
    folder: String,
    path: String,
    real: String,
    old: Option<Text>,
    /// None: the file goes away.
    new: Option<Text>,
}

/// What becomes of our own script.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HookScript {
    /// Before the entries. It is written also without any step.
    Write,
    Keep,
    /// After the entries, and only if all of them are gone. For the last agent.
    Remove,
}

impl HookScript {
    /// What these steps need. The last ones that go take the script with them.
    pub fn of(found: &Found, steps: &[Step], goal: Goal) -> Self {
        match (goal, found.script) {
            (Goal::SetUp, ScriptFound::Missing | ScriptFound::Old) => Self::Write,
            (Goal::Remove, ScriptFound::Current | ScriptFound::Old) => {
                let mut agents = found.agents.iter();
                let is_needed = agents
                    .any(|found| is_set_up(found) && !steps.iter().any(|step| step.is_for(found)));
                if is_needed { Self::Keep } else { Self::Remove }
            }
            _ => Self::Keep,
        }
    }
}

/// Also if nobody can say it.
fn is_set_up(found: &FoundAgent) -> bool {
    match &found.file.content {
        Content::Missing | Content::Shared(_) | Content::BrokenLink => false,
        Content::Text(text) => {
            let change = edit::remove(found.agent, Some(text));
            change.map_or(true, |change| change.state != Setup::NotSetUp)
        }
        Content::TooLarge | Content::NotPlain => true,
    }
}

impl Step {
    pub(crate) fn new(found: &FoundAgent, new: Option<Text>) -> Self {
        let file = &found.file;
        let old = match &file.content {
            Content::Text(text) => Some(text.clone()),
            _ => None,
        };
        Self {
            agent: found.agent,
            folder: found.folder.clone(),
            path: file.path.clone(),
            real: file.real.clone(),
            old,
            new,
        }
    }

    fn is_for(&self, found: &FoundAgent) -> bool {
        self.agent == found.agent && self.real == found.file.real
    }

    pub fn is_creation(&self) -> bool {
        self.old.is_none()
    }

    /// The file goes away and does not only lose our entries.
    pub fn is_deletion(&self) -> bool {
        self.old.is_some() && self.new.is_none()
    }

    /// Whether the text from before stays next to the file. Only one that this program has written
    /// to the last byte goes without it: in any other can be something of a person.
    pub fn keeps_copy(&self) -> bool {
        let Some(old) = &self.old else {
            return false;
        };
        let ours = || edit::plan(self.agent, None).ok()?.new;
        !self.is_deletion() || ours().is_none_or(|ours| *ours != **old)
    }

    /// For the look after the write: a folder that was typed is found only if it is asked for.
    pub fn place(&self) -> Option<Place> {
        Place::new(self.agent, &self.folder)
    }
}

/// Without paths and text.
impl fmt::Debug for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let length = |text: &Option<Text>| text.as_ref().map(|text| text.len());
        let (agent, old, new) = (self.agent, length(&self.old), length(&self.new));
        write!(f, "Step ({agent:?}, {old:?} to {new:?} bytes)")
    }
}
