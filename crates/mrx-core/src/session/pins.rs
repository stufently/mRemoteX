//! The sessions of tmux that a person wants to see first under their server.

use std::collections::{BTreeMap, HashSet};

use super::{MAX_SESSION_NAME, SessionState};
use crate::tree::NodeId;

/// Of one server.
const MAX_PINS: usize = 100;

impl SessionState {
    /// `name`: as tmux has it, not as it is shown.
    pub fn is_pinned(&self, server: NodeId, name: &str) -> bool {
        let names = self.pinned.get(&server);
        names.is_some_and(|names| names.iter().any(|pinned| pinned == name))
    }

    pub fn set_pinned(&mut self, server: NodeId, name: String, pinned: bool) {
        let names = self.pinned.entry(server).or_default();
        names.retain(|other| *other != name);
        names.extend(pinned.then_some(name));
        tidy(&mut self.pinned);
    }
}

/// A name that is too long goes as a whole: a part of it would be another session. The oldest of
/// too many goes.
pub(super) fn tidy(pinned: &mut BTreeMap<NodeId, Vec<String>>) {
    pinned.retain(|_, names| {
        let mut known = HashSet::new();
        names.retain(|name| {
            let is_name = !name.is_empty() && name.chars().count() <= MAX_SESSION_NAME;
            is_name && known.insert(name.clone())
        });
        names.drain(..names.len().saturating_sub(MAX_PINS));
        !names.is_empty()
    });
}
