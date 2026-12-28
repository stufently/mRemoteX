//! The connections to one server that can run commands.

use std::time::Instant;

pub(super) struct Connections<C>(Vec<Connection<C>>);

pub(super) struct Connection<C> {
    id: C,
    /// One after another.
    pub(super) failures: u32,
    /// When the server gave no channel the last time. None: it gives them.
    pub(super) refused: Option<Instant>,
}

/// The connection that is only for polls.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Own {
    Allowed,
    /// Being opened.
    Asked,
    /// Opened or failed.
    Used,
}

impl<C> Default for Connections<C> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<C: PartialEq> Connections<C> {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn add(&mut self, id: C) {
        self.0.push(Connection {
            id,
            failures: 0,
            refused: None,
        });
    }

    pub(super) fn remove(&mut self, id: &C) {
        self.0.retain(|connection| connection.id != *id);
    }

    pub(super) fn find(&mut self, id: &C) -> Option<&mut Connection<C>> {
        self.0.iter_mut().find(|connection| connection.id == *id)
    }

    /// The one to ask. One that hangs must not keep the others from being asked.
    pub(super) fn best(&self) -> Option<&C> {
        let open = self
            .0
            .iter()
            .filter(|connection| connection.refused.is_none());
        let best = open.min_by_key(|connection| connection.failures)?;
        Some(&best.id)
    }

    /// Without a `best`: the one that was refused first, and when the last one was.
    pub(super) fn busy(&self) -> Option<(&C, Instant)> {
        let refused = |connection: &Connection<C>| connection.refused;
        let first = self.0.iter().min_by_key(|connection| connection.refused)?;
        Some((&first.id, self.0.iter().filter_map(refused).max()?))
    }
}
