//! For Windows "Connections.json" and "connections.json" are one file.

use super::*;

fn respell(dir: &Path, name: &str, other: &str) {
    fs::rename(dir.join(name), dir.join(other)).unwrap();
    assert!(names(dir).contains(&other.to_owned()));
}

#[test]
fn files_in_capital_letters_are_found() {
    let (dir, document) = folder();
    let (mut store, ..) = open(dir.path());
    respell(dir.path(), "connections.json", "Connections.json");
    respell(dir.path(), "session.json.bak", "SESSION.JSON.BAK");
    respell(dir.path(), "secrets.mrx", "Secrets.mrx");
    fs::write(dir.path().join("Connections.JSON.Damaged-1"), "secret-name").unwrap();
    fs::write(dir.path().join("VAULT.mrx.Locked-1"), "x").unwrap();
    let extra = store.extra_files().unwrap();
    assert_eq!(names_of(&extra.readable), ["connections.json.damaged-1"]);
    assert_eq!(names_of(&extra.older_password), ["vault.mrx.locked-1"]);
    assert_eq!(turn_on(&mut store, &extra.readable).unwrap(), []);
    assert_eq!(names(dir.path()), ["VAULT.mrx.Locked-1", "vault.mrx"]);
    assert_nothing_readable(&files(dir.path()));
    drop(store);
    assert!(unlock(start(dir.path())).unwrap().1 == document);
}

#[test]
fn a_changed_file_in_capital_letters_is_a_conflict() {
    let (dir, _) = vault_folder();
    fs::write(dir.path().join("Known_Hosts.json"), "{}").unwrap();
    let failure = unlock(start(dir.path())).err().unwrap();
    assert!(
        matches!(&failure, UnlockFailure::Conflict { files } if files == &["known_hosts.json"]),
        "{failure:?}"
    );
}
