//! Writing files: what a crash, a power loss and links leave.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use mrx_store::{
    Content, DataFile, DataKey, Disk, Erased, FailingDisk, KeySlot, Leftovers, MAX_FILE, RealDisk,
    finish, replace, seal,
};
use tempfile::TempDir;

const TREE: DataFile = DataFile::Connections;
const OLDER: &[u8] = br#"{"version": 1, "nodes": ["older"]}"#;
const OLD: &[u8] = br#"{"version": 1, "nodes": ["old"]}"#;
const NEW: &[u8] = br#"{"version": 1, "nodes": ["the new one"]}"#;

fn real_disk() -> (TempDir, RealDisk) {
    let dir = tempfile::tempdir().unwrap();
    let disk = RealDisk::new(dir.path());
    (dir, disk)
}

fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    FailingDisk::load(dir).unwrap().files()
}

fn expected(files: &[(&str, &[u8])]) -> BTreeMap<String, Vec<u8>> {
    let owned = |&(name, content): &(&str, &[u8])| (name.to_owned(), content.to_vec());
    files.iter().map(owned).collect()
}

fn sealed() -> Vec<u8> {
    let slot = KeySlot::Dpapi { blob: vec![1; 40] };
    let key = DataKey::random().unwrap();
    seal(Content::Vault, &slot, &key, OLD).unwrap()
}

#[cfg(unix)]
fn link(target: &Path, name: &Path) {
    std::os::unix::fs::symlink(target, name).unwrap();
}

#[cfg(windows)]
fn link(target: &Path, name: &Path) {
    std::os::windows::fs::symlink_file(target, name).unwrap();
}

#[test]
fn replace_keeps_the_previous_copy() {
    let (dir, mut disk) = real_disk();
    replace(&mut disk, TREE, OLDER).unwrap();
    assert_eq!(files(dir.path()), expected(&[("connections.json", OLDER)]));
    replace(&mut disk, TREE, OLD).unwrap();
    replace(&mut disk, TREE, NEW).unwrap();
    let left = expected(&[("connections.json", NEW), ("connections.json.bak", OLD)]);
    assert_eq!(files(dir.path()), left);
    assert_eq!(
        disk.list().unwrap(),
        ["connections.json", "connections.json.bak"]
    );
}

#[test]
fn erase_leaves_nothing() {
    let (dir, mut disk) = real_disk();
    fs::write(dir.path().join("vault.mrx"), OLD).unwrap();
    assert_eq!(disk.erase("vault.mrx").unwrap(), Erased::Data);
    assert_eq!(disk.erase("vault.mrx").unwrap(), Erased::Data);
    assert!(files(dir.path()).is_empty());

    // Emptied before it is deleted: whoever has it open sees nothing either.
    fs::write(dir.path().join("vault.mrx"), OLD).unwrap();
    let mut opened = fs::File::open(dir.path().join("vault.mrx")).unwrap();
    disk.erase("vault.mrx").unwrap();
    let mut left = Vec::new();
    opened.read_to_end(&mut left).unwrap();
    assert!(left.is_empty());

    fs::create_dir(dir.path().join("folder")).unwrap();
    assert!(disk.erase("folder").is_err());
    assert!(dir.path().join("folder").is_dir());
    assert!(disk.list().unwrap().is_empty());
}

#[test]
fn erase_spares_the_target_of_a_link() {
    let (dir, mut disk) = real_disk();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("mine");
    fs::write(&target, OLD).unwrap();
    let names = ["soft", "hard"].map(|name| dir.path().join(name));
    link(&target, &names[0]);
    fs::hard_link(&target, &names[1]).unwrap();

    for name in ["soft", "hard"] {
        assert_eq!(disk.erase(name).unwrap(), Erased::LinkOnly, "{name}");
        assert_eq!(fs::read(&target).unwrap(), OLD, "{name}");
    }
    assert!(disk.list().unwrap().is_empty());
}

#[test]
fn nothing_is_written_through_a_link() {
    let (dir, mut disk) = real_disk();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("mine");
    fs::write(&target, OLD).unwrap();
    link(&target, &dir.path().join("connections.json.new"));
    replace(&mut disk, TREE, NEW).unwrap();
    assert_eq!(fs::read(&target).unwrap(), OLD);
    let file = dir.path().join("connections.json");
    assert!(!file.is_symlink());
    assert_eq!(fs::read(file).unwrap(), NEW);
}

#[test]
fn a_link_to_nothing_is_not_an_empty_store() {
    let (dir, disk) = real_disk();
    link(&dir.path().join("gone"), &dir.path().join("vault.mrx"));
    assert!(disk.read("vault.mrx").is_err());
    assert_eq!(disk.read("connections.json").unwrap(), None);
}

#[test]
fn only_names_in_the_folder_are_used() {
    let (dir, _) = real_disk();
    let inner = dir.path().join("inner");
    fs::create_dir(&inner).unwrap();
    let outside = dir.path().join("x");
    fs::write(&outside, OLD).unwrap();
    let mut disk = RealDisk::new(&inner);
    let absolute = outside.to_str().unwrap();
    for name in ["", ".", "..", "../x", "a/x", absolute] {
        assert!(disk.read(name).is_err(), "{name}");
        assert!(disk.erase(name).is_err(), "{name}");
        assert!(disk.rename(name, "y").is_err(), "{name}");
    }
    assert!(disk.write_new("../y", NEW).is_err());
    assert_eq!(fs::read(&outside).unwrap(), OLD);
}

#[test]
fn too_large_files_are_neither_written_nor_read() {
    let (dir, mut disk) = real_disk();
    replace(&mut disk, TREE, OLD).unwrap();
    let before = files(dir.path());
    let error = replace(&mut disk, TREE, &vec![b' '; MAX_FILE + 1]).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::FileTooLarge);
    assert_eq!(files(dir.path()), before);

    let file = fs::File::create(dir.path().join("vault.mrx")).unwrap();
    file.set_len(MAX_FILE as u64 + 1).unwrap();
    let error = disk.read("vault.mrx").map(|_| ()).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::FileTooLarge);
    file.set_len(MAX_FILE as u64).unwrap();
    assert_eq!(
        disk.read("vault.mrx").unwrap().map(|file| file.len()),
        Some(MAX_FILE)
    );
}

#[test]
fn lost_erase_leaves_no_data() {
    let mut disk = FailingDisk::new([("vault.mrx", sealed())]).lose([0]);
    disk.erase("vault.mrx").unwrap();
    let after = disk.after_power_loss();
    assert_eq!(after.files(), expected(&[("vault.mrx", b"")]));
    assert_eq!(after.read("vault.mrx").unwrap(), None);

    // The same on a real disk.
    let (dir, disk) = real_disk();
    after.copy_to(dir.path()).unwrap();
    assert_eq!(files(dir.path()), after.files());
    assert_eq!(disk.read("vault.mrx").unwrap(), None);
}

#[test]
fn whole_new_file_is_finished() {
    let vault = sealed();
    let mut newer = b"MRXSTORE\x02\0\0\0".to_vec();
    newer.extend(b"only a newer version can check this");
    for (file, content) in [
        (TREE, NEW),
        (TREE, br#"{"version": 2, "future": true}"#),
        (DataFile::Vault, &vault),
        (DataFile::Vault, &newer),
    ] {
        let new = format!("{}.new", file.name());
        // An erased file whose deletion was lost is the same as no file.
        for old in [None, Some((file.name().to_owned(), Vec::new()))] {
            let (dir, mut disk) = real_disk();
            let written = [(new.clone(), content.to_vec())];
            let files_before = FailingDisk::new(written.into_iter().chain(old));
            files_before.copy_to(dir.path()).unwrap();
            assert_eq!(finish(&mut disk, file).unwrap(), Leftovers::default());
            assert_eq!(files(dir.path()), expected(&[(file.name(), content)]));
        }
    }
}

#[test]
fn cut_new_file_is_ignored() {
    let vault = sealed();
    for (file, content) in [(TREE, NEW), (DataFile::Vault, &vault)] {
        let new = format!("{}.new", file.name());
        for len in 0..content.len() {
            let mut disk = FailingDisk::new([(new.clone(), content[..len].to_vec())]);
            assert_eq!(finish(&mut disk, file).unwrap(), Leftovers::default());
            assert!(disk.files().is_empty(), "{len} bytes");
        }
    }
}

#[test]
fn an_existing_file_wins_over_a_new_one() {
    let damaged = b"damaged";
    let mut disk = FailingDisk::new([
        ("connections.json", damaged.to_vec()),
        ("connections.json.new", NEW.to_vec()),
        ("connections.json.bak", OLD.to_vec()),
        ("connections.json.bak.new", OLD.to_vec()),
        ("session.json.new", NEW.to_vec()),
    ]);
    finish(&mut disk, TREE).unwrap();
    let left = expected(&[
        ("connections.json", damaged),
        ("connections.json.bak", OLD),
        ("session.json.new", NEW),
    ]);
    assert_eq!(disk.files(), left);
}

#[test]
fn finish_names_what_it_cannot_clean_up() {
    let (dir, mut disk) = real_disk();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("mine");
    fs::write(&target, NEW).unwrap();
    fs::write(dir.path().join("connections.json"), OLD).unwrap();
    fs::hard_link(&target, dir.path().join("connections.json.new")).unwrap();
    fs::create_dir(dir.path().join("connections.json.bak.new")).unwrap();
    let left = Leftovers {
        links: vec!["connections.json.new".to_owned()],
        not_erased: vec!["connections.json.bak.new".to_owned()],
    };
    assert_eq!(finish(&mut disk, TREE).unwrap(), left);
    assert_eq!(fs::read(&target).unwrap(), NEW);
}

/// Every stop, with every combination of lost renames, with and without `sync_dir`.
#[test]
fn a_power_loss_leaves_the_old_or_the_new_file() {
    let before = FailingDisk::new([
        ("connections.json", OLD.to_vec()),
        ("connections.json.bak", OLDER.to_vec()),
    ]);
    let mut full = before.clone();
    replace(&mut full, TREE, NEW).unwrap();
    let operations = full.operations();
    assert_eq!(operations, 5);

    for stop in 0..=operations {
        for lost in 0..1_usize << operations {
            for dir_sync_works in [true, false] {
                let lost: Vec<_> = (0..operations).filter(|n| lost >> n & 1 == 1).collect();
                let context = format!("stop {stop}, lost {lost:?}, sync {dir_sync_works}");
                let mut disk = before.clone().stop_after(stop).lose(lost.clone());
                if !dir_sync_works {
                    disk = disk.without_dir_sync();
                }
                let result = replace(&mut disk, TREE, NEW);
                assert_eq!(result.is_ok(), stop == operations, "{context}");

                let mut after = disk.after_power_loss();
                finish(&mut after, TREE).unwrap();
                let files = after.files();
                let tree = files["connections.json"].as_slice();
                let copy = files["connections.json.bak"].as_slice();
                assert_eq!(files.len(), 2, "{context}");
                assert!(
                    [(OLD, OLDER), (OLD, OLD), (NEW, OLD), (NEW, OLDER)].contains(&(tree, copy)),
                    "{context}"
                );
                if result.is_ok() && (dir_sync_works || lost.is_empty()) {
                    assert_eq!((tree, copy), (NEW, OLD), "{context}");
                }
            }
        }
    }
}

#[test]
fn the_first_file_is_there_or_not() {
    for stop in 0..=3 {
        for lost in [vec![], vec![1]] {
            let mut disk = FailingDisk::new::<String>([]).stop_after(stop).lose(lost);
            let _ = replace(&mut disk, TREE, NEW);
            let mut after = disk.after_power_loss();
            finish(&mut after, TREE).unwrap();
            let left: &[(&str, &[u8])] = if stop == 0 {
                &[]
            } else {
                &[("connections.json", NEW)]
            };
            assert_eq!(after.files(), expected(left), "stop {stop}");
        }
    }
}

/// The rules of the disk for tests: the tests of the store rely on them.
#[test]
fn a_lost_rename_stays_lost_until_its_name_is_needed() {
    let start = || FailingDisk::new([("a", OLD.to_vec())]).without_dir_sync();
    let mut disk = start().lose([1]);
    disk.write_new("a", NEW).unwrap();
    disk.rename("a.new", "a").unwrap();
    disk.sync_dir().unwrap();
    assert_eq!(disk.files(), expected(&[("a", NEW)]));
    let after = disk.after_power_loss();
    assert_eq!(after.files(), expected(&[("a", OLD), ("a.new", NEW)]));

    disk.write_new("a", OLDER).unwrap();
    let after = disk.after_power_loss();
    assert_eq!(after.files(), expected(&[("a", NEW), ("a.new", OLDER)]));

    // Both are lost: the old data is back, although it was erased under this name.
    let mut disk = start().lose([1, 2]);
    disk.write_new("a", NEW).unwrap();
    disk.rename("a.new", "a").unwrap();
    disk.erase("a").unwrap();
    let after = disk.after_power_loss();
    assert_eq!(after.files(), expected(&[("a", OLD), ("a.new", b"")]));
}

#[test]
fn nothing_works_after_a_stop() {
    let mut disk = FailingDisk::new([("a", OLD.to_vec())]).stop_after(0);
    assert!(disk.write_new("b", NEW).is_err());
    assert!(disk.write_new("c", NEW).is_err());
    assert!(disk.rename("a", "d").is_err());
    assert!(disk.erase("a").is_err());
    assert!(disk.read("a").is_err());
    let left = expected(&[("a", OLD), ("b.new", &NEW[..NEW.len() / 2])]);
    assert_eq!(disk.after_power_loss().files(), left);
}

#[test]
fn reader_never_sees_a_missing_file() {
    let (dir, mut disk) = real_disk();
    let contents = [OLD.repeat(500), NEW.repeat(500)];
    replace(&mut disk, TREE, &contents[0]).unwrap();
    let done = AtomicBool::new(false);
    thread::scope(|scope| {
        let reader = scope.spawn(|| {
            let disk = RealDisk::new(dir.path());
            let mut reads = 0;
            while !done.load(Ordering::Relaxed) {
                let content = disk.read(TREE.name()).unwrap().expect("a missing file");
                assert!(contents.contains(&content), "a file of two halves");
                reads += 1;
            }
            reads
        });
        for turn in 0..1000 {
            disk.write_new(TREE.name(), &contents[turn % 2]).unwrap();
            disk.rename("connections.json.new", TREE.name()).unwrap();
        }
        done.store(true, Ordering::Relaxed);
        assert!(reader.join().unwrap() > 0);
    });
}
