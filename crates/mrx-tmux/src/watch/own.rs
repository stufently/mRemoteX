//! The connection that is only for polls, and when there may be another one.

use super::Watch;

/// The connection that is only for polls.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Own {
    Allowed,
    /// Being opened.
    Asked,
    /// Opened, lost on its way or not needed any more. The next connection of a tab allows
    /// another one.
    Used,
    /// The login has failed or needs an answer. The same again would lock the address out.
    NeedsPerson,
}

/// Who wants the connection of a tab.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Begins {
    #[default]
    ByPerson,
    Alone,
}

impl<C: Clone + PartialEq> Watch<C> {
    /// The connection of a tab can run commands now.
    pub fn connected(&mut self, id: C, begins: Begins) {
        if self.connections.find(&id).is_some() {
            return;
        }
        match (self.own.get(), begins) {
            (Own::Asked, _) | (Own::NeedsPerson, Begins::Alone) => {}
            _ => self.own.set(Own::Allowed),
        }
        self.add(id);
    }

    /// The connection only for polls can run commands now.
    pub fn own_connected(&mut self, id: C) {
        self.own.set(Own::Used);
        self.add(id);
    }

    fn add(&mut self, id: C) {
        self.connections.add(id);
        if self.slow {
            self.due = None;
        }
    }

    /// The login of the connection only for polls has failed, or nobody was there to answer.
    /// There is no other one before a person connects again.
    pub fn own_failed(&mut self) {
        self.own.set(Own::NeedsPerson);
        self.give_up_if_refused();
    }

    /// The connection only for polls was lost before its login was over, or is not wanted any
    /// more. There is no other one before a tab connects again.
    pub fn own_dropped(&mut self) {
        self.own.set(Own::Used);
        self.give_up_if_refused();
    }
}
