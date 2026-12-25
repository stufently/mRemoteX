//! Other programs that have a file open while it is saved.

use super::*;
use std::os::windows::fs::OpenOptionsExt;

const FILE_SHARE_READ: u32 = 1;

#[test]
fn a_file_that_stays_open_is_saved_later() {
    let (dir, _) = folder();
    let (mut store, mut document, _) = open(dir.path());
    for file in ["secrets.mrx", "connections.json"] {
        let id = document.tree.children(None)[0];
        set_password(&mut document, id, Some(file));
        let mut options = fs::File::options();
        options.read(true).share_mode(FILE_SHARE_READ);
        let opened = options.open(dir.path().join(file)).unwrap();
        let error = store.save(connections(&document)).unwrap_err();
        assert!(
            matches!(error, StoreError::Io(named, _) if named.name() == file),
            "{error:?}"
        );
        drop(opened);
        store.save(connections(&document)).unwrap();
    }
    drop(store);
    let (_, read, warnings) = open(dir.path());
    assert!(read == document);
    assert_eq!(warnings, []);
}
