//! When there is a copy, and what it does not take the place of.

use super::*;
use mrx_store::{Keep, connections_to_json};

/// Somebody went back to version 1 and changed something: both files stay.
#[test]
fn another_old_copy_is_not_replaced() {
    for ((mut files, document), name) in [(open_files(), TREE), (vault_files(), VAULT)] {
        let copy = copy_of(name);
        files.insert(copy.clone(), b"from an earlier upgrade".to_vec());
        let disk = share(FailingDisk::new(files.clone()));
        save_all(&mut store(&disk), &changed(&document));
        let after = files_of(&disk);
        assert!(after[&copy] == files[name]);
        let aside = named(&after, &format!("{name}.outside-"));
        assert_eq!(aside, [b"from an earlier upgrade"]);
    }
}

#[test]
fn a_file_of_this_version_gets_no_copy() {
    let (document, _) = example();
    for with_password in [false, true] {
        let disk = share(FailingDisk::new::<String>([]));
        let mut first = store(&disk);
        if with_password {
            turn_on(&mut first, &[]).unwrap();
        }
        save_all(&mut first, &document);
        drop(first);
        save_all(&mut store(&disk), &changed(&document));
        assert!(files_of(&disk).keys().all(|name| !name.contains(".v1")));
    }
}

/// The answer to a conflict writes the vault, too.
#[test]
fn keeping_the_vault_keeps_its_old_file() {
    let (mut files, document) = vault_files();
    let theirs = connections_to_json(&changed(&document).tree).unwrap();
    files.insert(TREE.to_owned(), theirs.to_vec());
    let disk = share(FailingDisk::new(files.clone()));
    let opened = conflict(start(&disk)).resolve(&MASTER.into(), Keep::Vault);
    let (_, kept, _) = ready(opened.ok().unwrap());
    assert!(kept == document);
    let after = files_of(&disk);
    assert!(after[&copy_of(VAULT)] == files[VAULT] && after[VAULT] != files[VAULT]);
    assert_eq!(
        named(&after, "connections.json.outside-"),
        [theirs.to_vec()]
    );
}

/// `Store::keep_mine` writes the old bytes, so they are still to be kept.
#[test]
fn a_file_that_was_put_back_is_still_an_old_one() {
    let (files, document) = open_files();
    let disk = share(FailingDisk::new(files.clone()));
    let mut store = store(&disk);
    put(&disk, TREE, b"theirs");
    store.keep_mine(DataFile::Connections).unwrap();
    store.save(connections(&changed(&document))).unwrap();
    assert!(files_of(&disk)[&copy_of(TREE)] == files[TREE]);
}
