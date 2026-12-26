//! Writing files: what a crash, a power loss and links leave.

mod links;
mod model;
mod power_loss;
#[cfg(windows)]
mod sharing;

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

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
fn only_names_in_the_folder_are_used() {
    let (dir, _) = real_disk();
    let inner = dir.path().join("inner");
    fs::create_dir(&inner).unwrap();
    let outside = dir.path().join("x");
    fs::write(&outside, OLD).unwrap();
    let mut disk = RealDisk::new(&inner);
    fs::write(inner.join("z"), OLD).unwrap();
    let absolute = outside.to_str().unwrap();
    // Windows would see only the part before the NUL.
    for name in ["", ".", "..", "../x", "a/x", absolute, "z\0", "z\0x"] {
        assert!(disk.read(name).is_err(), "{name}");
        assert!(disk.erase(name).is_err(), "{name}");
        assert!(disk.rename(name, "y").is_err(), "{name}");
        assert!(disk.rename("z", name).is_err(), "{name}");
    }
    assert!(disk.write_new("../y", NEW).is_err());
    assert_eq!(fs::read(&outside).unwrap(), OLD);
    assert_eq!(disk.list().unwrap(), ["z"]);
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
                // Windows replaces no file that somebody has open. Without a pause this
                // thread could keep it open at every attempt.
                if cfg!(windows) {
                    thread::sleep(Duration::from_millis(1));
                }
            }
            reads
        });
        let written = (0..1000).try_for_each(|turn| {
            disk.write_new(TREE.name(), &contents[turn % 2])?;
            disk.rename("connections.json.new", TREE.name())
        });
        // Also after an error, or the reader would never end.
        done.store(true, Ordering::Relaxed);
        assert!(reader.join().unwrap() > 0);
        written.unwrap();
    });
}

#[cfg(unix)]
#[test]
fn other_users_cannot_read_the_files() {
    use std::os::unix::fs::PermissionsExt as _;

    let (dir, mut disk) = real_disk();
    replace(&mut disk, TREE, OLD).unwrap();
    replace(&mut disk, TREE, NEW).unwrap();
    for name in ["connections.json", "connections.json.bak"] {
        let mode = fs::metadata(dir.path().join(name)).unwrap().permissions();
        assert_eq!(mode.mode() & 0o777, 0o600, "{name}");
    }
}
