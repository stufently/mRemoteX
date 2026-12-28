//! Which tab connects next, when many want to.

use std::mem;

use crate::retry::Failure;

const MAX_CONNECTING: usize = 4;

/// The tabs that connect without a person. At most four of them are between `start` and the end
/// of the login, and only one for each server: with a wrong password one login fails, not six.
/// An open question of a login keeps the place.
///
/// `T` is a tab and `S` the account it logs in to. Every tab that `start` returns must come back
/// with `logged_in`, `failed` or `drop`. Words about an unknown tab change nothing.
///
/// Whoever calls this passes on only what comes from the present try of a tab, and drops what
/// former connections say. A tab closed during its login is no refusal: the next one starts.
pub struct Queue<T, S> {
    /// Those that wait are in their order.
    tabs: Vec<Tab<T, S>>,
    /// Whose saved password was refused.
    refused: Vec<S>,
}

struct Tab<T, S> {
    id: T,
    server: S,
    step: Step,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Waiting,
    Connecting {
        /// Another login has failed meanwhile, so this one is the last.
        stopped: bool,
        /// Another password was saved meanwhile. This login has the one before.
        outdated: bool,
    },
    LoggedIn,
    /// The network failed. The tab will want again.
    Resting,
}

impl Step {
    const BEGUN: Self = Self::Connecting {
        stopped: false,
        outdated: false,
    };
}

impl<T, S> Default for Queue<T, S> {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            refused: Vec::new(),
        }
    }
}

impl<T: Clone + PartialEq, S: Clone + PartialEq> Queue<T, S> {
    /// The tab may connect when its turn comes. Nothing changes for one that connects already:
    /// tell first how that has ended.
    pub fn want(&mut self, id: T, server: S) {
        match self.find(&id) {
            Some(tab) if matches!(tab.step, Step::Connecting { .. }) => {}
            Some(tab) if tab.step == Step::Waiting => tab.server = server,
            _ => self.put(id, server, Step::Waiting),
        }
    }

    /// A person has made the tab connect at once, whatever the queue says. It takes a place.
    pub fn started(&mut self, id: T, server: S) {
        self.put(id, server, Step::BEGUN);
    }

    pub fn logged_in(&mut self, id: T) {
        // One that waits has a new try before it: this is about the last one.
        if let Some(tab) = self.find(&id).filter(|tab| tab.step != Step::Waiting) {
            tab.step = Step::LoggedIn;
        }
    }

    /// Also for a connection that is lost after the login. Returns the tabs that must not
    /// connect again without a person; this one can be among them. The queue forgets them.
    pub fn failed(&mut self, id: T, kind: Failure) -> Vec<T> {
        let Some(tab) = self.find(&id) else {
            return Vec::new();
        };
        match (kind, tab.step) {
            (Failure::Network, Step::Waiting) => Vec::new(),
            (Failure::Network, Step::Connecting { stopped: true, .. }) => {
                self.drop(id.clone());
                vec![id]
            }
            (Failure::Network, _) => {
                tab.step = Step::Resting;
                Vec::new()
            }
            (Failure::Login, step) => {
                let server = tab.server.clone();
                if matches!(step, Step::Connecting { .. } | Step::LoggedIn) {
                    self.drop(id);
                }
                self.stop(&server)
            }
        }
    }

    /// The server did not take the saved password. The login goes on with a question, so the
    /// tab keeps its place. Returns the same as `failed`. Says nothing about a password that was
    /// saved during this login.
    pub fn saved_refused(&mut self, id: T) -> Vec<T> {
        let Some(tab) = self.find(&id) else {
            return Vec::new();
        };
        let (server, step) = (tab.server.clone(), tab.step);
        if matches!(step, Step::Connecting { outdated: true, .. }) {
            return Vec::new();
        }
        if self.may_send_saved(&server) {
            self.refused.push(server.clone());
        }
        let stopped = self.stop(&server);
        // This one has its question now and may come back after a loss.
        if let Some(tab) = self.find(&id) {
            tab.step = step;
        }
        stopped
    }

    /// There is another saved password, or none.
    pub fn saved_changed(&mut self, server: S) {
        self.refused.retain(|refused| *refused != server);
        for tab in self.tabs.iter_mut().filter(|tab| tab.server == server) {
            if let Step::Connecting { outdated, .. } = &mut tab.step {
                *outdated = true;
            }
        }
    }

    pub fn may_send_saved(&self, server: &S) -> bool {
        !self.refused.contains(server)
    }

    /// The tab is closed or no longer belongs to a session.
    pub fn drop(&mut self, id: T) {
        self.tabs.retain(|tab| tab.id != id);
    }

    /// The tabs that connect now.
    pub fn start(&mut self) -> Vec<T> {
        let connecting = |tab: &&Tab<T, S>| matches!(tab.step, Step::Connecting { .. });
        let busy: Vec<_> = self.tabs.iter().filter(connecting).collect();
        let mut places = MAX_CONNECTING.saturating_sub(busy.len());
        let mut servers: Vec<S> = busy.iter().map(|tab| tab.server.clone()).collect();
        let mut started = Vec::new();
        for tab in &mut self.tabs {
            if places == 0 {
                break;
            }
            if tab.step == Step::Waiting && !servers.contains(&tab.server) {
                tab.step = Step::BEGUN;
                places -= 1;
                servers.push(tab.server.clone());
                started.push(tab.id.clone());
            }
        }
        started
    }

    fn find(&mut self, id: &T) -> Option<&mut Tab<T, S>> {
        self.tabs.iter_mut().find(|tab| tab.id == *id)
    }

    /// At the end of the order.
    fn put(&mut self, id: T, server: S, step: Step) {
        self.drop(id.clone());
        self.tabs.push(Tab { id, server, step });
    }

    /// Takes out all of the server that wait or will want again. Those with a connection keep it.
    fn stop(&mut self, server: &S) -> Vec<T> {
        let mut stopped = Vec::new();
        for mut tab in mem::take(&mut self.tabs) {
            if tab.server == *server {
                match &mut tab.step {
                    Step::Waiting | Step::Resting => {
                        stopped.push(tab.id);
                        continue;
                    }
                    Step::Connecting { stopped, .. } => *stopped = true,
                    Step::LoggedIn => {}
                }
            }
            self.tabs.push(tab);
        }
        stopped
    }
}
