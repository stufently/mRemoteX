//! Other programs that have the file open while it is replaced.

use std::os::windows::fs::OpenOptionsExt;
use std::time::Duration;

use super::*;

const FILE_SHARE_READ: u32 = 1;

/// A disk whose next step is the rename, and the path of the current file.
fn before_the_rename() -> (TempDir, RealDisk, std::path::PathBuf) {
    let (dir, mut disk) = real_disk();
    replace(&mut disk, TREE, OLD).unwrap();
    disk.write_new(TREE.name(), NEW).unwrap();
    let path = dir.path().join(TREE.name());
    (dir, disk, path)
}

/// Open the whole time, so trying again would not help.
#[test]
fn a_file_that_is_open_as_rust_opens_it_is_replaced() {
    let (_dir, mut disk, path) = before_the_rename();
    let mut opened = fs::File::open(&path).unwrap();
    disk.rename("connections.json.new", TREE.name()).unwrap();
    assert_eq!(fs::read(&path).unwrap(), NEW);
    let mut old = Vec::new();
    opened.read_to_end(&mut old).unwrap();
    assert_eq!(old, OLD);
}

#[test]
fn a_rename_waits_for_a_program_that_does_not_share() {
    let (_dir, mut disk, path) = before_the_rename();
    let mut options = fs::File::options();
    options.read(true).share_mode(FILE_SHARE_READ);
    let opened = options.open(&path).unwrap();
    thread::scope(|scope| {
        scope.spawn(move || {
            thread::sleep(Duration::from_millis(100));
            drop(opened);
        });
        disk.rename("connections.json.new", TREE.name()).unwrap();
    });
    assert_eq!(fs::read(&path).unwrap(), NEW);
}
