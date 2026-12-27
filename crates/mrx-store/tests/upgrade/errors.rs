//! The first save with everything that can go wrong.

use super::*;
use mrx_store::StoreError;

/// Reads the disk as the next start does. The old file is there, under one name or the other.
fn check(disk: &FailingDisk, old: &Files, name: &str, documents: [&Document; 2], context: &str) {
    let disk = share(FailingDisk::new(disk.files()));
    let document = read(&disk).1;
    assert!(documents.contains(&&document), "{context}");
    let after = files_of(&disk);
    let is_old = after[name] == old[name];
    let is_kept = after.get(&copy_of(name)) == Some(&old[name]);
    assert!(is_old || is_kept, "{context}: {:?}", names(&after));
    // A copy is whole or not there.
    assert!(is_kept || !after.contains_key(&copy_of(name)), "{context}");
    assert!(
        after.keys().all(|name| !name.ends_with(".new")),
        "{context}"
    );
}

fn one_more_server(document: &Document) -> Document {
    let mut document = document.clone();
    server(&mut document, "b.example");
    document
}

/// The numbers of the first operation of the save and of the one after its last.
fn operations(files: &Files, document: &Document) -> (usize, usize) {
    let disk = share(FailingDisk::new(files.clone()));
    let mut store = store(&disk);
    let first = disk.lock().unwrap().operations();
    store.save(connections(document)).unwrap();
    let end = disk.lock().unwrap().operations();
    (first, end)
}

#[test]
fn an_error_never_loses_the_old_file() {
    for ((files, document), name) in [(open_files(), TREE), (vault_files(), VAULT)] {
        let changed = one_more_server(&document);
        let (first, end) = operations(&files, &changed);
        let mut untouched = 0;
        for failed in first..end {
            let context = format!("{name}, failed {failed}");
            let disk = share(FailingDisk::new(files.clone()).fail([failed]));
            let mut store = store(&disk);
            let error = store.save(connections(&changed)).unwrap_err();
            // The first three write the copy: nothing else has begun.
            if failed < first + 3 {
                let file = if name == TREE {
                    DataFile::Connections
                } else {
                    DataFile::Vault
                };
                assert!(
                    matches!(&error, StoreError::Io(named, _) if *named == file),
                    "{context}: {error:?}"
                );
                let after = files_of(&disk);
                assert!(
                    files.iter().all(|(name, old)| after[name] == *old),
                    "{context}"
                );
                untouched += 1;
            }
            check(
                &disk.lock().unwrap().clone(),
                &files,
                name,
                [&document, &changed],
                &context,
            );
            // The next save works, and the copy is still the old file.
            store.save(connections(&changed)).expect(&context);
            let after = files_of(&disk);
            assert!(after[&copy_of(name)] == files[name], "{context}");
            assert!(read(&disk).1 == changed, "{context}");
        }
        assert_eq!(untouched, 3);
    }
}

#[test]
fn a_power_loss_never_loses_the_old_file() {
    for ((files, document), name) in [(open_files(), TREE), (vault_files(), VAULT)] {
        let changed = one_more_server(&document);
        let (first, end) = operations(&files, &changed);
        for dir_sync_works in [true, false] {
            for stop in first..=end {
                for a in first..=stop {
                    for b in a..=stop {
                        // The last one stands for no loss.
                        let lost = [a, b].into_iter().filter(|&lost| lost < stop);
                        let context =
                            format!("{name}, stop {stop}, lost {a} and {b}, sync {dir_sync_works}");
                        let disk = FailingDisk::new(files.clone()).stop_after(stop).lose(lost);
                        let disk = share(match dir_sync_works {
                            true => disk,
                            false => disk.without_dir_sync(),
                        });
                        let _ = store(&disk).save(connections(&changed));
                        let disk = disk.lock().unwrap().clone();
                        for disk in [disk.after_power_loss(), FailingDisk::new(disk.files())] {
                            check(&disk, &files, name, [&document, &changed], &context);
                        }
                    }
                }
            }
        }
    }
}

/// The rename of the copy was lost and that of the new file was not.
#[test]
fn a_whole_copy_gets_its_name_at_the_next_start() {
    for ((files, _), name) in [(open_files(), TREE), (vault_files(), VAULT)] {
        let new = copy_of(name) + ".new";
        let cut = files[name][..files[name].len() / 2].to_vec();
        for (content, is_whole) in [(files[name].clone(), true), (cut, false)] {
            let mut before = files.clone();
            before.insert(new.clone(), content.clone());
            let disk = share(FailingDisk::new(before.clone()));
            read(&disk);
            let after = files_of(&disk);
            assert!(!after.contains_key(&new));
            assert_eq!(after.get(&copy_of(name)), is_whole.then_some(&content));

            // It does not take the place of another one.
            before.insert(copy_of(name), b"kept".to_vec());
            let disk = share(FailingDisk::new(before));
            read(&disk);
            assert!(!files_of(&disk).contains_key(&new));
            assert!(files_of(&disk)[&copy_of(name)] == b"kept");
        }
    }
}
