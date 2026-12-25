//! Every stop of a transition, with every loss of names.

use super::*;
use mrx_store::Erased;
use std::io;

/// Notes which operations change names. No other can be lost.
struct Watched {
    disk: Shared,
    changes: Arc<Mutex<Vec<usize>>>,
}

impl Watched {
    fn note(&self) {
        let number = look(&self.disk).operations();
        self.changes.lock().unwrap().push(number);
    }
}

impl Disk for Watched {
    fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        self.disk.read(name)
    }

    fn is_link(&self, name: &str) -> io::Result<bool> {
        self.disk.is_link(name)
    }

    fn write_new(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        self.disk.write_new(name, bytes)
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.note();
        self.disk.rename(from, to)
    }

    fn erase(&mut self, name: &str) -> io::Result<Erased> {
        if look(&self.disk).files().contains_key(name) {
            self.note();
        }
        self.disk.erase(name)
    }

    fn sync_dir(&mut self) -> io::Result<()> {
        self.disk.sync_dir()
    }

    fn list(&self) -> io::Result<Vec<String>> {
        self.disk.list()
    }
}

pub struct Case {
    /// Operations that were done, counted from the first of the transition.
    pub done: usize,
    pub finished: bool,
    /// Every name is on the disk.
    pub nothing_lost: bool,
    pub text: String,
}

/// Runs `act` with every stop. `check` gets the disk after a power loss that lost no
/// name, one, all, or two if the system promises nothing.
pub fn everywhere<T>(
    before: &FailingDisk,
    open: impl Fn(Box<dyn Disk>) -> T,
    act: impl Fn(T),
    check: impl Fn(FailingDisk, &Case),
) {
    let disk = share(before.clone());
    let changes = Arc::default();
    let watched = Watched {
        disk: disk.clone(),
        changes: Arc::clone(&changes),
    };
    let opened = open(Box::new(watched));
    let first = look(&disk).operations();
    changes.lock().unwrap().clear();
    act(opened);
    let end = look(&disk).operations();
    let changes = changes.lock().unwrap().clone();
    assert!(end > first && !changes.is_empty());

    for dir_sync_works in [true, false] {
        for stop in first..=end {
            let mut losses = vec![Vec::new()];
            let done: Vec<_> = changes.iter().copied().filter(|n| *n < stop).collect();
            for (i, a) in done.iter().enumerate() {
                losses.push(vec![*a]);
                if !dir_sync_works {
                    losses.extend(done[i + 1..].iter().map(|b| vec![*a, *b]));
                }
            }
            losses.push(done);
            for lost in losses {
                let text = format!("stop {stop}, lost {lost:?}, sync {dir_sync_works}");
                let case = Case {
                    done: stop - first,
                    finished: stop == end,
                    nothing_lost: lost.is_empty() || dir_sync_works && stop == end,
                    text,
                };
                let mut disk = before.clone().stop_after(stop).lose(lost);
                if !dir_sync_works {
                    disk = disk.without_dir_sync();
                }
                let disk = share(disk);
                act(open(Box::new(disk.clone())));
                check(look(&disk).after_power_loss(), &case);
            }
        }
    }
}

pub fn on_home(disk: Box<dyn Disk>) -> Opened {
    open_on(disk, home()).unwrap()
}

pub fn unlocked(disk: Box<dyn Disk>) -> Box<Store> {
    unlock(on_home(disk)).unwrap().0
}

/// The next start of the program.
pub fn next(disk: &FailingDisk) -> (Shared, Opened) {
    let disk = share(FailingDisk::new(disk.files()));
    let opened = start(&disk);
    (disk, opened)
}

/// The names of those that have something in them.
pub fn with_content(disk: &FailingDisk) -> Vec<String> {
    let files = disk.files().into_iter();
    let files = files.filter(|(_, content)| !content.is_empty());
    files.map(|(name, _)| name).collect()
}

/// A vault with the last of these documents, and its copy with the one before.
pub fn vault_of(documents: &[&Document]) -> FailingDisk {
    let disk = share(FailingDisk::new::<String>([]));
    let (mut store, ..) = ready(start(&disk));
    turn_on(&mut store, &[]).unwrap();
    for document in documents {
        save_all(&mut store, document);
        store.save(connections(document)).unwrap();
    }
    FailingDisk::new(look(&disk).files())
}

/// Two documents that differ in everything. The passwords belong to the addresses.
pub fn two_documents() -> (Document, Document) {
    let steps = steps();
    let (mut old, _) = example();
    old.tree = steps.documents[0].tree.clone();
    old.secrets = steps.documents[0].secrets.clone();
    let mut new = old.clone();
    new.tree = steps.documents[1].tree.clone();
    new.secrets = steps.documents[1].secrets.clone();
    new.known_hosts.push(host_key("new.example"));
    new.session.active = Some(0);
    (old, new)
}
