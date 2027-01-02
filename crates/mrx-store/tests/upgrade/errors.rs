//! The first save with everything that can go wrong.

use super::*;
use mrx_store::StoreError;

/// Reads the disk as the next start does. The old file is there, under one name or the other.
fn check(disk: &FailingDisk, old: &Old, changed: &Document, context: &str) {
    let disk = share(FailingDisk::new(disk.files()));
    let document = read(&disk).1;
    assert!([&old.document, changed].contains(&&document), "{context}");
    let after = files_of(&disk);
    for (name, copy) in &old.copies {
        let is_old = after[*name] == old.files[*name];
        let is_kept = after.get(*copy) == Some(&old.files[*name]);
        assert!(is_old || is_kept, "{context}: {:?}", names(&after));
        // A copy is whole or not there.
        assert!(is_kept || !after.contains_key(*copy), "{context}");
    }
    assert!(
        after.keys().all(|name| !name.ends_with(".new")),
        "{context}"
    );
}

/// The numbers of the first operation of the save and of the one after its last.
fn operations(old: &Old, document: &Document) -> (usize, usize) {
    let disk = share(FailingDisk::new(old.files.clone()));
    let mut store = store(&disk);
    let first = disk.lock().unwrap().operations();
    store.save(old.part(document)).unwrap();
    let end = disk.lock().unwrap().operations();
    (first, end)
}

#[test]
fn an_error_never_loses_an_old_file() {
    for old in Old::all() {
        let changed = old.changed();
        let (first, end) = operations(&old, &changed);
        for failed in first..end {
            let context = format!("{}, failed {failed}", old.copy);
            let disk = share(FailingDisk::new(old.files.clone()).fail([failed]));
            let mut store = store(&disk);
            let error = store.save(old.part(&changed)).unwrap_err();
            // Three operations write a copy. Before the last one nothing else has begun.
            if let Some((name, _)) = old.copies.get((failed - first) / 3) {
                assert!(
                    matches!(&error, StoreError::Io(named, _) if named.name() == *name),
                    "{context}: {error:?}"
                );
                let after = files_of(&disk);
                assert!(
                    old.files.iter().all(|(name, old)| after[name] == *old),
                    "{context}"
                );
            }
            check(&disk.lock().unwrap().clone(), &old, &changed, &context);
            // The next save works, and the copy is still the old file.
            store.save(old.part(&changed)).expect(&context);
            old.assert_kept(&files_of(&disk), &context);
            assert!(read(&disk).1 == changed, "{context}");
        }
        assert!(end - first > old.copies.len() * 3);
    }
}

#[test]
fn a_power_loss_never_loses_an_old_file() {
    for old in Old::all() {
        let changed = old.changed();
        let first = operations(&old, &changed).0;
        for dir_sync_works in [true, false] {
            let disk = FailingDisk::new(old.files.clone()).recording();
            let disk = share(match dir_sync_works {
                true => disk,
                false => disk.without_dir_sync(),
            });
            store(&disk).save(old.part(&changed)).unwrap();
            let moments = disk.lock().unwrap().moments();
            for (stop, moment) in moments.iter().enumerate().skip(first) {
                // No loss is the stop itself. A pair of the same is one loss.
                check(
                    moment,
                    &old,
                    &changed,
                    &format!("{}, stop {stop}", old.copy),
                );
                let names = moment.can_be_lost();
                for lost in names.iter().flat_map(|a| names.iter().map(|b| [*a, *b])) {
                    let context = format!(
                        "{}, stop {stop}, lost {lost:?}, sync {dir_sync_works}",
                        old.copy
                    );
                    let disk = moment.clone().lose(lost).after_power_loss();
                    check(&disk, &old, &changed, &context);
                }
            }
        }
    }
}

/// The rename of the copy was lost and that of the new file was not.
#[test]
fn a_whole_copy_gets_its_name_at_the_next_start() {
    for old in Old::all() {
        let Old {
            files, name, copy, ..
        } = &old;
        let new = format!("{copy}.new");
        let cut = files[*name][..files[*name].len() / 2].to_vec();
        for (content, is_whole) in [(files[*name].clone(), true), (cut, false)] {
            let mut before = files.clone();
            before.insert(new.clone(), content.clone());
            let disk = share(FailingDisk::new(before.clone()));
            read(&disk);
            let after = files_of(&disk);
            assert!(!after.contains_key(&new));
            assert_eq!(after.get(*copy), is_whole.then_some(&content));

            // It does not take the place of another one.
            before.insert((*copy).to_owned(), b"kept".to_vec());
            let disk = share(FailingDisk::new(before));
            read(&disk);
            assert!(!files_of(&disk).contains_key(&new));
            assert!(files_of(&disk)[*copy] == b"kept");
        }
    }
}
