//! Every stop of a transition, with every loss of names.

use std::collections::BTreeSet;

use super::*;

pub struct Case {
    /// Operations that were done, counted from the first of the transition.
    pub done: usize,
    pub finished: bool,
    /// Every name is on the disk.
    pub nothing_lost: bool,
    pub dir_sync_works: bool,
    pub text: String,
}

/// Runs `act` and looks at every moment of it. `check` gets the disk after a stop there, and
/// after a power loss that lost one name, two or all. A disk that is the same as one before is
/// not checked again.
pub fn everywhere<T>(
    before: &FailingDisk,
    open: impl Fn(&Shared) -> T,
    act: impl Fn(T),
    check: impl Fn(FailingDisk, &Case),
) {
    for dir_sync_works in [true, false] {
        let disk = before.clone().recording();
        let disk = share(match dir_sync_works {
            true => disk,
            false => disk.without_dir_sync(),
        });
        let opened = open(&disk);
        let first = look(&disk).operations();
        act(opened);
        let moments = look(&disk).moments();
        let end = moments.len() - 1;
        assert!(end > first);
        let mut seen = BTreeSet::new();
        // The last one first: of the same disks it is the one that has to fulfil the most.
        for (stop, moment) in moments.into_iter().enumerate().skip(first).rev() {
            let mut names = moment.can_be_lost();
            names.retain(|number| *number >= first);
            let pairs = names
                .iter()
                .flat_map(|a| names.iter().map(|b| vec![*a, *b]));
            let losses = [Vec::new(), names.clone()].into_iter().chain(pairs);
            for lost in losses {
                let case = Case {
                    done: stop - first,
                    finished: stop == end,
                    nothing_lost: lost.is_empty() || dir_sync_works && stop == end,
                    dir_sync_works,
                    text: format!("stop {stop}, lost {lost:?}, sync {dir_sync_works}"),
                };
                let disk = moment.clone().lose(lost).after_power_loss();
                if seen.insert((disk.files(), case.nothing_lost, case.finished)) {
                    check(disk, &case);
                }
            }
        }
    }
}

pub fn unlocked(disk: &Shared) -> Box<Store> {
    unlock(start(disk)).unwrap().0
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
