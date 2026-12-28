//! The connections to one server that can run commands.

pub(super) struct Connections<C>(Vec<Connection<C>>);

pub(super) struct Connection<C> {
    id: C,
    /// One after another.
    pub(super) failures: u32,
    /// The server gave no channel. That stays so until the connection ends.
    pub(super) refused: bool,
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
            refused: false,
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
        let open = self.0.iter().filter(|connection| !connection.refused);
        let best = open.min_by_key(|connection| connection.failures)?;
        Some(&best.id)
    }
}
