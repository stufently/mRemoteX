//! Which operations on names a power loss leaves.

use std::collections::{BTreeMap, BTreeSet};

/// The files by name, as indexes of their contents.
pub(super) type Names = BTreeMap<String, usize>;

#[derive(Clone)]
pub(super) enum Change {
    Create(String, usize),
    Rename(String, String),
    Remove(String),
}

impl Change {
    fn names(&self) -> Vec<&str> {
        match self {
            Self::Create(name, _) | Self::Remove(name) => vec![name],
            Self::Rename(from, to) => vec![from, to],
        }
    }

    pub(super) fn apply(&self, names: &mut Names) {
        match self {
            Self::Create(name, index) => {
                names.insert(name.clone(), *index);
            }
            Self::Rename(from, to) => {
                if let Some(index) = names.remove(from) {
                    names.insert(to.clone(), index);
                }
            }
            Self::Remove(name) => {
                names.remove(name);
            }
        }
    }
}

#[derive(Clone)]
pub(super) struct Journal {
    /// What is on the disk for sure.
    synced: Names,
    /// What was done since, and the number of the operation if it can be lost.
    changes: Vec<(Change, Option<usize>)>,
}

impl Journal {
    pub(super) fn new(synced: Names) -> Self {
        let changes = Vec::new();
        Self { synced, changes }
    }

    pub(super) fn add(&mut self, change: Change, operation: Option<usize>) {
        self.changes.push((change, operation));
    }

    pub(super) fn can_be_lost(&self) -> Vec<usize> {
        self.changes
            .iter()
            .filter_map(|(_, number)| *number)
            .collect()
    }

    /// Goes back from the last change. A lost one has happened if a later one that has
    /// happened uses one of its names.
    pub(super) fn after_power_loss(&self, lost: &BTreeSet<usize>) -> Names {
        let mut used = BTreeSet::new();
        let mut happened = Vec::new();
        for (change, operation) in self.changes.iter().rev() {
            let names = change.names();
            let is_lost = operation.is_some_and(|number| lost.contains(&number));
            if !is_lost || names.iter().any(|name| used.contains(name)) {
                used.extend(names);
                happened.push(change);
            }
        }
        let mut names = self.synced.clone();
        for change in happened.into_iter().rev() {
            change.apply(&mut names);
        }
        names
    }
}
