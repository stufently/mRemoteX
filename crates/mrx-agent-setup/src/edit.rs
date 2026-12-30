//! What the settings of an agent have to be with our hooks, and without them.

mod cut;
mod entries;
mod insert;
mod json;
mod ours;
mod plugin;

use std::fmt;

use mrx_core::Agent;
use zeroize::Zeroizing;

use entries::Entries;
use json::Json;
pub(crate) use plugin::revision;

/// Bytes of a file with settings. A longer one is not read.
pub const MAX_FILE: usize = 1024 * 1024;

/// Why the settings of an agent stay as they are.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refused {
    /// The agent does not know all the events that we need.
    TooOld,
    /// It did not say its version.
    NoVersion,
    NotJson,
    /// The agent itself does not read a file with comments. Or, in one that can have them, a
    /// comment is among our entries and would go away with them.
    Comments,
    TooLarge,
    /// It is JSON, but not what the agent has there. Of OpenCode: the file is not ours.
    UnknownShape,
    /// A symbolic link to nothing.
    BrokenLink,
    /// Not an ordinary file, one with a second name, one of another user, or one that cannot be
    /// read or changed.
    NotPlain,
    /// The place of our script has something else.
    ForeignScript,
}

/// What there was before the change.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Setup {
    NotSetUp,
    /// There is nothing to do.
    SetUp,
    /// Some of our entries are missing or of another version.
    NeedsUpdate,
}

/// What a person has to know, because our hooks alone do not help then.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Warning {
    /// `disableAllHooks` of the settings, or the hooks of Codex are turned off.
    HooksOff,
    /// `allowManagedHooksOnly`: only those of the administrator run.
    OnlyManagedHooks,
    /// `config.toml` of Codex has hooks, too. It does not like two places for them.
    TwoPlaces,
    /// Hooks of others stand behind ours and get another number. Codex asks about them again.
    AsksAgain,
}

pub struct Change {
    /// The whole file. None: there was no file before our entries, and there will be none.
    pub new: Option<Zeroizing<Vec<u8>>>,
    /// Our lines, as they come into the file. Nothing of the others is in them.
    pub added: Vec<String>,
    pub state: Setup,
    pub warnings: Vec<Warning>,
}

/// Without the text of the file.
impl fmt::Debug for Change {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            new,
            added,
            state,
            warnings,
        } = self;
        let bytes = new.as_ref().map(|new| new.len());
        let added = added.len();
        write!(
            f,
            "Change ({state:?}, {bytes:?} bytes, {added} lines, {warnings:?})"
        )
    }
}

/// Puts our entries in. `old` is the file as it is, None if there is none. Old entries of ours go
/// away. New ones come after those of others: Codex remembers a hook by its number in the list.
pub fn plan(agent: Agent, old: Option<&[u8]>) -> Result<Change, Refused> {
    if agent == Agent::OpenCode {
        return plugin::plan(old);
    }
    let json = Json::read(old.unwrap_or_default(), agent)?;
    let entries = Entries::find(&json, agent)?;
    let mut change = Change {
        new: old.map(|old| Zeroizing::new(old.to_vec())),
        added: Vec::new(),
        state: entries.state(),
        warnings: json.warnings(),
    };
    if change.state == Setup::SetUp {
        return Ok(change);
    }
    let mut rest = None;
    if entries.found.iter().any(|entry| entry.is_stale) {
        let cut = cut::cut(&json, &entries, |entry| entry.is_stale)?;
        change.warn_of(agent, cut.others_move);
        rest = Some(cut.text);
    }
    // Every place in the text is another one now.
    let old = match &rest {
        Some(rest) => rest.as_ref().map(|rest| rest.as_slice()),
        None => old,
    };
    let json = Json::read(old.unwrap_or_default(), agent)?;
    let entries = Entries::find(&json, agent)?;
    let (new, added) = insert::insert(&json, &entries, old.is_none());
    // Nothing goes to the server that this program itself would not take for done.
    let json = Json::read(&new, agent)?;
    if Entries::find(&json, agent)?.state() != Setup::SetUp {
        return Err(Refused::UnknownShape);
    }
    drop(json);
    change.new = Some(new);
    change.added = added;
    Ok(change)
}

/// Takes all entries of ours out.
pub fn remove(agent: Agent, old: Option<&[u8]>) -> Result<Change, Refused> {
    if agent == Agent::OpenCode {
        return plugin::remove(old);
    }
    let json = Json::read(old.unwrap_or_default(), agent)?;
    let entries = Entries::find(&json, agent)?;
    let mut change = Change {
        new: old.map(|old| Zeroizing::new(old.to_vec())),
        added: Vec::new(),
        state: entries.state(),
        warnings: Vec::new(),
    };
    if change.state != Setup::NotSetUp {
        let cut = cut::cut(&json, &entries, |_| true)?;
        change.warn_of(agent, cut.others_move);
        if let Some(new) = &cut.text {
            let json = Json::read(new, agent)?;
            if Entries::find(&json, agent)?.state() != Setup::NotSetUp {
                return Err(Refused::UnknownShape);
            }
        }
        change.new = cut.text;
    }
    Ok(change)
}

impl Change {
    fn warn_of(&mut self, agent: Agent, others_move: bool) {
        if others_move && agent == Agent::Codex {
            self.warnings.push(Warning::AsksAgain);
        }
    }
}
