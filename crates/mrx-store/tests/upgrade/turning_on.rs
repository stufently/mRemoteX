//! A vault from before an upgrade, when the master password was off and is turned on again.

use super::*;
use mrx_store::{Keep, MasterError, connections_to_json};

/// The person has kept the open files, so there is no vault any more, only its old copy.
#[test]
fn turning_on_asks_about_an_old_vault() {
    let (mut files, document) = vault_files();
    files.insert(copy_of(VAULT), files[VAULT].clone());
    let theirs = connections_to_json(&changed(&document).tree).unwrap();
    files.insert(TREE.to_owned(), theirs.to_vec());
    let disk = share(FailingDisk::new(files.clone()));
    let opened = conflict(start(&disk)).resolve(&MASTER.into(), Keep::OpenFiles);
    let mut store = ready(opened.ok().unwrap()).0;

    let before = files_of(&disk);
    assert!(before[&copy_of(VAULT)] == files[VAULT] && !before.contains_key(VAULT));
    let agreed = shown(&store, &[&copy_of(VAULT)]);
    let error = turn_on(&mut store, &[]).unwrap_err();
    assert!(
        matches!(&error, MasterError::FilesLeft(names) if *names == [copy_of(VAULT)]),
        "{error:?}"
    );
    assert!(files_of(&disk) == before && !store.has_master_password());

    assert_eq!(turn_on(&mut store, &agreed).unwrap(), []);
    let after = files_of(&disk);
    assert!(!after.contains_key(&copy_of(VAULT)));
    // These stay, as in stage 1.
    assert_eq!(named(&after, "vault.mrx.outside-"), [files[VAULT].clone()]);
}

/// Nobody can say more about these than that they must go: no name yet, or nothing in it.
#[test]
fn turning_on_removes_what_needs_no_question() {
    let (files, _) = open_files();
    let (vault, _) = vault_files();
    let whole = &vault[VAULT];
    let new = copy_of(VAULT) + ".new";
    for (name, content) in [
        (&new, &whole[..]),
        (&new, &whole[..whole.len() / 2]),
        (&copy_of(VAULT), b""),
    ] {
        let disk = share(FailingDisk::new(files.clone()));
        let mut store = store(&disk);
        put(&disk, name, content);
        assert_eq!(turn_on(&mut store, &[]).unwrap(), []);
        assert!(!files_of(&disk).contains_key(name), "{name}");
    }

    // It must work: the next start would make a copy of it.
    let disk = share(FailingDisk::new(files.clone()));
    let mut store = store(&disk);
    put(&disk, &new, whole);
    let next = disk.lock().unwrap().operations();
    let failing = disk.lock().unwrap().clone().fail([next]);
    *disk.lock().unwrap() = failing;
    turn_on(&mut store, &[]).unwrap_err();
    assert!(!store.has_master_password() && files_of(&disk)[TREE] == files[TREE]);
}
