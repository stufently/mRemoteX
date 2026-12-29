use std::collections::BTreeMap;

use mrx_tmux::queue::Queue;
use mrx_tmux::retry::Failure;

use super::{Random, SEEDS, STEPS};

const TABS: u64 = 18;
const SERVERS: u64 = 6;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tab {
    Waiting,
    Connecting,
    /// Logged in, stopped or between two tries.
    Other,
}

#[test]
fn every_tab_gets_its_turn() {
    let mut most = 0;
    for seed in 1..=SEEDS {
        let mut random = Random(seed);
        let mut queue = Queue::default();
        let mut tabs: BTreeMap<u64, Tab> = BTreeMap::new();
        for step in 0..STEPS + 100 {
            let id = random.below(TABS);
            let known = tabs.get(&id).copied();
            let mut stopped = vec![];
            // At the end all goes well, and nothing new comes.
            let event = if step < STEPS { random.below(8) } else { 4 };
            match event {
                0 | 1 => {
                    queue.want(id, id % SERVERS);
                    if known != Some(Tab::Connecting) {
                        tabs.insert(id, Tab::Waiting);
                    }
                }
                2 => {
                    queue.drop(id);
                    tabs.remove(&id);
                }
                3 => {
                    stopped = queue.failed(id, Failure::Login);
                    if known == Some(Tab::Connecting) {
                        tabs.insert(id, Tab::Other);
                    }
                }
                4 => {
                    // Anyone at random, or the first that connects.
                    let first = tabs.iter().find(|(_, tab)| **tab == Tab::Connecting);
                    let id = first.map_or(id, |(id, _)| *id);
                    queue.logged_in(id);
                    if tabs.get(&id) == Some(&Tab::Connecting) {
                        tabs.insert(id, Tab::Other);
                    }
                }
                5 => {
                    stopped = queue.failed(id, Failure::Network);
                    if known == Some(Tab::Connecting) {
                        tabs.insert(id, Tab::Other);
                    }
                }
                6 => {
                    let before = queue.before(&id);
                    if let Some(first) = before.first() {
                        assert_eq!(known, Some(Tab::Waiting));
                        assert_eq!(tabs.insert(*first, Tab::Waiting), Some(Tab::Connecting));
                        queue.give_way(first, &id);
                        let started = queue.start();
                        assert_eq!(started, [id], "{seed}");
                        tabs.insert(id, Tab::Connecting);
                    }
                }
                _ => stopped = queue.saved_refused(id),
            }
            for id in stopped {
                assert_ne!(tabs[&id], Tab::Connecting, "{seed}");
                tabs.insert(id, Tab::Other);
            }
            for id in queue.start() {
                assert_eq!(tabs.insert(id, Tab::Connecting), Some(Tab::Waiting));
            }
            let connecting = tabs.iter().filter(|(_, tab)| **tab == Tab::Connecting);
            let mut servers: Vec<_> = connecting.map(|(id, _)| id % SERVERS).collect();
            let count = servers.len();
            most = most.max(count);
            servers.sort_unstable();
            servers.dedup();
            assert!(count <= 4 && servers.len() == count, "{seed}");
        }
        assert!(tabs.values().all(|tab| *tab == Tab::Other), "{seed}");
    }
    assert_eq!(most, 4);
}
