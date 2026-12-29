//! Whose turn it is.

use super::{MAX_CONNECTING, Queue, Step, Tab};

impl<T: Clone + PartialEq, S: Clone + PartialEq> Queue<T, S> {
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

    /// Those that this waiting tab waits for: the login to its server, or all if no place is free.
    /// Not one that is the last for its server.
    pub fn before(&self, id: &T) -> Vec<T> {
        let mut tabs = self.tabs.iter();
        let waits = tabs.find(|tab| tab.id == *id && tab.step == Step::Waiting);
        let Some(waiting) = waits else {
            return Vec::new();
        };
        let connecting = |tab: &&Tab<T, S>| matches!(tab.step, Step::Connecting { .. });
        let busy: Vec<_> = self.tabs.iter().filter(connecting).collect();
        let same = |tab: &&&Tab<T, S>| tab.server == waiting.server;
        let in_the_way: Vec<_> = match busy.iter().any(|tab| same(&tab)) {
            true => busy.iter().filter(same).collect(),
            false if busy.len() >= MAX_CONNECTING => busy.iter().collect(),
            false => Vec::new(),
        };
        let stays = |tab: &&&Tab<T, S>| !matches!(tab.step, Step::Connecting { stopped: true, .. });
        let ids = in_the_way.into_iter().filter(|tab| stays(&tab));
        ids.map(|tab| tab.id.clone()).collect()
    }

    /// This one has broken off its login for the waiting tab `next`, which is the first one now. It
    /// waits for another turn behind all others.
    pub fn give_way(&mut self, id: &T, next: &T) {
        for (id, is_first) in [(id, false), (next, true)] {
            if let Some(index) = self.tabs.iter().position(|tab| tab.id == *id) {
                let mut tab = self.tabs.remove(index);
                tab.step = Step::Waiting;
                let place = if is_first { 0 } else { self.tabs.len() };
                self.tabs.insert(place, tab);
            }
        }
    }
}
