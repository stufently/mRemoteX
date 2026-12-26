//! What a change of the master password does with other files of the folder.

use super::*;

/// Otherwise the next start would offer old open files in the place of the vault.
#[test]
fn open_files_that_stay_are_known_after_a_change() {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, ..) = open(dir.path());
    let (document, _) = example();
    save_all(&mut store, &document);
    let open_files = files(dir.path());
    turn_on(&mut store, &[]).unwrap();
    // As if they could not be deleted.
    for (name, content) in open_files {
        fs::write(dir.path().join(name), content).unwrap();
    }
    change(&mut store, &[]).unwrap();
    drop(store);
    let unlocked = locked(start(dir.path())).unlock(&NEW.into());
    let (_, read, warnings) = unlocked.map_err(|(_, failure)| failure).unwrap();
    assert!(read == document);
    assert_eq!(warnings, []);
    assert!(files(dir.path()).keys().eq(["vault.mrx", "vault.mrx.bak"]));
}

/// Whatever the window gives, only vaults under a former password are deleted.
#[test]
fn a_change_deletes_nothing_but_older_vaults() {
    let (dir, _) = vault_folder();
    let path = |name: &str| dir.path().join(name);
    let others = [
        "settings.json",
        "secrets.mrx.unreadable-1",
        "connections.json.outside-1",
    ];
    for name in others {
        fs::write(path(name), "x").unwrap();
    }
    let mut agreed = others.map(str::to_owned).to_vec();
    agreed.push("vault.mrx.bak".to_owned());
    assert_eq!(change(&mut unlocked(dir.path()), &agreed).unwrap(), []);
    let after = files(dir.path());
    assert!(others.iter().all(|name| after[*name] == b"x"));
    assert!(opens(&after["vault.mrx.bak"], NEW));
}
