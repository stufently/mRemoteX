//! A synchronization brings another vault while the key is made: no operation of ours tells
//! when that is, so it comes before one of the reads.

use super::losses::{two_documents, vault_of};
use super::question::Repaired;
use super::*;
use mrx_store::{
    Content, DataFile, MasterError, Sums, connections_to_json, read_header, seal,
    unwrap_with_password, vault_to_json,
};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

fn brings(before: usize, disk: &Shared, content: &[u8]) -> (Box<dyn Disk>, Arc<AtomicUsize>) {
    let reads = Arc::new(AtomicUsize::new(0));
    let own = Repaired {
        disk: disk.clone(),
        name: "vault.mrx",
        reads: reads.clone(),
        before,
        content: content.to_vec(),
        late: Arc::default(),
    };
    (Box::new(own), reads)
}

/// Turning off has written the tree, but it has lost the rename of the vault with the list.
pub fn lost_rename(document: &Document) -> BTreeMap<String, Vec<u8>> {
    let mut files = vault_of(&[document]).files();
    let tree = connections_to_json(&document.tree).unwrap().to_vec();
    let sealed = read_header(&files["vault.mrx"]).unwrap();
    let key = unwrap_with_password(sealed.slot(), &MASTER.into()).unwrap();
    let name = "connections.json".to_owned();
    let list = Sums::from([(name.clone(), Sha256::digest(&tree).into())]);
    let json = vault_to_json(document, &list).unwrap();
    let new = seal(Content::Vault, sealed.slot(), &key, &json).unwrap();
    files.insert("vault.mrx.new".to_owned(), new);
    files.insert(name, tree);
    files
}

/// The rename is done again, but only over the vault that has the same content.
#[test]
fn a_lost_rename_is_not_done_over_another_vault() {
    let (old, document) = two_documents();
    let files = lost_rename(&document);
    let theirs = vault_with(&vault_to_json(&old, &Sums::new()).unwrap());

    // Without them it is finished.
    let disk = share(FailingDisk::new(files.clone()));
    assert!(unlock(start(&disk)).unwrap().1 == document);

    let mut runs = 0;
    for before in 0.. {
        let disk = share(FailingDisk::new(files.clone()));
        let (own, reads) = brings(before, &disk, &theirs);
        let _ = unlock(open_on(own, home()).unwrap());
        if reads.load(Ordering::Relaxed) <= before {
            break;
        }
        assert!(has(&look(&disk), &theirs), "before read {before}");
        runs += 1;
    }
    assert!(runs > 10);
}

/// Their vault knows the open files, so there is nothing to ask about.
#[test]
fn a_question_is_about_the_vault_that_is_there() {
    let (old, document) = two_documents();
    let mut files = vault_of(&[&old]).files();
    let tree = connections_to_json(&document.tree).unwrap().to_vec();
    let name = "connections.json".to_owned();
    let list = Sums::from([(name.clone(), Sha256::digest(&tree).into())]);
    let theirs = vault_with(&vault_to_json(&document, &list).unwrap());
    files.insert(name, tree);

    let mut conflicts = 0;
    for before in 0.. {
        let disk = share(FailingDisk::new(files.clone()));
        let (own, reads) = brings(before, &disk, &theirs);
        let result = unlock(open_on(own, home()).unwrap());
        if reads.load(Ordering::Relaxed) <= before {
            break;
        }
        conflicts += usize::from(result.is_err());
    }
    // Only while the question itself remembers the vault and its copies.
    assert!(conflicts <= 3, "{conflicts}");
}

/// The leftovers are in our vault. Without it they can be the only place.
#[test]
fn turning_off_erases_leftovers_only_next_to_our_vault() {
    let (old, document) = two_documents();
    let files = saved(&[&document]).files();
    let first = share(FailingDisk::new(files.clone()));
    turn_on(&mut store(&first), &[]).unwrap();
    let vault = FailingDisk::new(look(&first).files());
    let theirs = vault_with(&vault_to_json(&old, &Sums::new()).unwrap());

    let (own, reads) = brings(usize::MAX, &share(vault.clone()), &theirs);
    let opened = unlock(open_on(own, home()).unwrap());
    let unlocking = reads.load(Ordering::Relaxed);
    drop(opened);

    let disk = share(vault);
    // One read is the check before the key.
    let (own, _) = brings(unlocking + 1, &disk, &theirs);
    let mut store = unlock(open_on(own, home()).unwrap()).unwrap().0;
    let tree = &files["connections.json"];
    replace_outside(&disk, "connections.json", tree);
    let error = store.remove_master_password(&MASTER.into()).unwrap_err();
    assert!(
        matches!(
            error,
            MasterError::Store(StoreError::ChangedOutside(DataFile::Vault))
        ),
        "{error:?}"
    );
    let after = look(&disk).files();
    assert!(after["vault.mrx"] == theirs);
    assert!(after["connections.json"] == *tree);
}
