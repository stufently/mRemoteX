//! Turning the master password on, with everything that can go wrong.

use super::*;
use mrx_store::MasterError;

/// Was damaged once. A person agreed to delete it.
const EXTRA: &str = "connections.json.damaged-1";

fn before() -> (FailingDisk, Document) {
    let steps = steps();
    let (mut document, _) = example();
    document.tree = steps.documents[1].tree.clone();
    document.secrets = steps.documents[1].secrets.clone();
    let mut files = saved(&[&steps.documents[0], &document]).files();
    files.insert(EXTRA.to_owned(), b"{ a.example".to_vec());
    (FailingDisk::new(files), document)
}

/// Next to the tree there is a whole one whose rename has failed. It must never count.
fn store(disk: &Shared) -> Box<Store> {
    let store = super::store(disk);
    let old = look(disk).files()["connections.json.bak"].clone();
    let mut disk = disk.lock().unwrap();
    disk.write_new("connections.json", &old).unwrap();
    store
}

fn act(store: &mut Store) -> Result<Vec<Warning>, MasterError> {
    let agreed = shown(store, &[EXTRA]);
    turn_on(store, &agreed)
}

/// The names of those that have something in them.
fn with_content(disk: &FailingDisk) -> Vec<String> {
    let files = disk.files().into_iter();
    let files = files.filter(|(_, content)| !content.is_empty());
    files.map(|(name, _)| name).collect()
}

/// The next start. Whether there is a master password.
fn check(disk: &FailingDisk, document: &Document, context: &str) -> bool {
    let disk = share(FailingDisk::new(disk.files()));
    match start(&disk) {
        Opened::Ready(_, read, warnings) => {
            assert!(read == *document, "{context}");
            assert_eq!(warnings, [], "{context}");
            false
        }
        opened => {
            let (_, read, warnings) = unlock(opened).expect(context);
            assert!(read == *document, "{context}");
            assert_eq!(warnings, [], "{context}");
            assert_eq!(with_content(&look(&disk)), ["vault.mrx"], "{context}");
            true
        }
    }
}

#[test]
fn every_stop_of_turning_on_keeps_everything() {
    let (before, document) = before();
    let (first, end) = operations(&before, store, |mut store| {
        act(&mut store).unwrap();
    });
    let mut seen = Vec::new();
    for stop in first..=end {
        let disk = share(before.clone().stop_after(stop));
        let _ = act(&mut store(&disk));
        let disk = FailingDisk::new(look(&disk).files());
        seen.push(check(&disk, &document, &format!("stop {stop}")));
    }
    assert!(seen.is_sorted() && !seen[0] && seen[seen.len() - 1]);
}

#[test]
fn a_power_loss_while_turning_on_loses_nothing() {
    let (before, document) = before();
    let (first, end) = operations(&before, store, |mut store| {
        act(&mut store).unwrap();
    });
    let mut seen = [0, 0];
    for dir_sync_works in [true, false] {
        for stop in first..=end {
            // What comes after the stop cannot be lost.
            for lost in losses(first, stop) {
                if dir_sync_works && lost.len() == 2 {
                    // Pairs are for a system that promises nothing.
                    continue;
                }
                let context = format!("stop {stop}, lost {lost:?}, sync {dir_sync_works}");
                let mut disk = before.clone().stop_after(stop).lose(lost);
                if !dir_sync_works {
                    disk = disk.without_dir_sync();
                }
                let disk = share(disk);
                let done = act(&mut store(&disk)).is_ok();
                let disk = look(&disk).after_power_loss();
                if done && stop == end {
                    // On the disk itself, before the next start can clean it up.
                    let left = with_content(&disk);
                    assert!(
                        left == ["vault.mrx"] || (left == ["vault.mrx.new"] && !dir_sync_works),
                        "{context}: {left:?}"
                    );
                }
                seen[usize::from(check(&disk, &document, &context))] += 1;
            }
        }
    }
    assert!(seen[0] > 5 && seen[1] > 100, "{seen:?}");
}

/// It is whole and there is no other, but the store does not know it as saved.
#[test]
fn a_first_save_that_failed_stops_the_switch() {
    let (document, _) = example();
    let save = |store: &mut Store| store.save(connections(&document));
    let empty = FailingDisk::new::<String>([]);
    let (first, _) = operations(&empty, super::store, |mut store| {
        save(&mut store).unwrap();
    });
    // The passwords take three operations, then the tree is written and renamed.
    let disk = share(empty.fail([first + 4]));
    let mut store = super::store(&disk);
    save(&mut store).unwrap_err();
    let before = look(&disk).files();
    assert!(before.contains_key("connections.json.new"));
    let error = turn_on(&mut store, &[]).unwrap_err();
    let file = mrx_store::DataFile::Connections;
    assert!(
        matches!(error, MasterError::Store(StoreError::Io(named, _)) if named == file),
        "{error:?}"
    );
    assert!(look(&disk).files() == before);
    save_all(&mut store, &document);
    turn_on(&mut store, &[]).unwrap();
    assert!(check(&look(&disk), &document, "after another save"));
}

/// The program goes on after one or two errors. Whatever it said, the next save is found.
#[test]
fn errors_while_turning_on_hide_no_save() {
    let (before, document) = before();
    let mut changed = document.clone();
    changed.known_hosts.push(host_key("new.example"));
    let save =
        |store: &mut Store| store.save(mrx_store::Part::KnownHosts(changed.known_hosts.clone()));
    let (first, end) = operations(&before, store, |mut store| {
        act(&mut store).unwrap();
    });
    let (mut off, mut on, mut stuck) = (0, 0, 0);
    // One more: what is tried again after an error.
    for a in first..=end {
        for b in a..=end {
            let context = format!("failed {a} and {b}");
            let disk = share(before.clone().fail([a, b]));
            let mut store = store(&disk);
            let result = act(&mut store);
            let after = FailingDisk::new(look(&disk).files());
            if matches!(result, Err(MasterError::Store(StoreError::RestartNeeded))) {
                let error = save(&mut store).unwrap_err();
                assert!(matches!(error, StoreError::RestartNeeded), "{context}");
                assert!(look(&disk).files() == after.files(), "{context}");
                check(&after, &document, &context);
                stuck += 1;
                continue;
            }
            assert_eq!(result.is_ok(), store.has_master_password(), "{context}");
            if let Ok(warnings) = result {
                // Every readable file is named.
                for name in with_content(&after) {
                    let warning = Warning::OpenFileLeft(name.clone());
                    assert!(
                        name == "vault.mrx" || warnings.contains(&warning),
                        "{context}"
                    );
                }
                on += 1;
            } else {
                off += 1;
            }
            // The second error can meet the save.
            if save(&mut store).is_err() {
                save(&mut store).expect(&context);
            }
            // Leftovers are still known after the save, so this is no conflict.
            let disk = share(FailingDisk::new(look(&disk).files()));
            let read = match start(&disk) {
                Opened::Ready(_, read, _) => read,
                opened => unlock(opened).expect(&context).1,
            };
            assert!(read == changed, "{context}");
            if store.has_master_password() {
                let left = with_content(&look(&disk));
                assert_eq!(left, ["vault.mrx", "vault.mrx.bak"], "{context}");
            }
        }
    }
    assert!(off > 3 && on > 10 && stuck > 0, "{off} {on} {stuck}");
}
