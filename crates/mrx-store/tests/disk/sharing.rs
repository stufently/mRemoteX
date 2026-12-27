//! Other programs that have the file open while it is replaced.

use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;

use super::*;

const FILE_SHARE_READ: u32 = 1;

/// A disk whose next step is the rename, and the path of the current file, which
/// somebody has open.
fn open_before_the_rename() -> (TempDir, RealDisk, PathBuf, fs::File) {
    let (dir, mut disk) = real_disk();
    replace(&mut disk, TREE, OLD).unwrap();
    disk.write_new(TREE.name(), NEW).unwrap();
    let path = dir.path().join(TREE.name());
    let mut options = fs::File::options();
    options.read(true).share_mode(FILE_SHARE_READ);
    let opened = options.open(&path).unwrap();
    (dir, disk, path, opened)
}

#[test]
fn a_file_that_stays_open_is_not_lost() {
    let (_dir, mut disk, path, opened) = open_before_the_rename();
    let new = "connections.json.new";
    assert!(disk.rename(new, TREE.name()).is_err());
    assert_eq!(fs::read(&path).unwrap(), OLD);
    assert_eq!(disk.read(new).unwrap().as_deref(), Some(NEW));

    drop(opened);
    disk.rename(new, TREE.name()).unwrap();
    assert_eq!(fs::read(&path).unwrap(), NEW);
}

#[test]
fn a_rename_waits_for_another_program() {
    let (_dir, mut disk, path, opened) = open_before_the_rename();
    thread::scope(|scope| {
        scope.spawn(move || {
            thread::sleep(Duration::from_millis(100));
            drop(opened);
        });
        disk.rename("connections.json.new", TREE.name()).unwrap();
    });
    assert_eq!(fs::read(&path).unwrap(), NEW);
}

/// Otherwise the program would say that a password is gone, and it is still there.
#[test]
fn a_file_that_stays_open_is_not_called_erased() {
    let (_dir, mut disk, path, opened) = open_before_the_rename();
    assert!(disk.erase(TREE.name()).is_err());
    assert_eq!(fs::read(&path).unwrap(), OLD);

    // It has the right content, so this is no question about another file.
    let sum = disk.fingerprint(TREE.name()).unwrap();
    assert!(disk.erase_if(TREE.name(), sum.as_ref()).is_err());
    assert_eq!(fs::read(&path).unwrap(), OLD);

    drop(opened);
    assert_eq!(disk.erase(TREE.name()).unwrap(), Erased::Data);
    assert!(!path.exists());
}
