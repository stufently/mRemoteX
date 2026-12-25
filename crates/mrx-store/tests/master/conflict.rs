//! Open files next to the vault.

use super::*;

#[test]
fn leftovers_go_after_the_right_password() {
    let (dir, document) = interrupted();
    let path = |name: &str| dir.path().join(name);
    // Some are gone already, one is emptied, and one was being written.
    fs::remove_file(path("connections.json")).unwrap();
    fs::write(path("session.json.bak"), "").unwrap();
    fs::write(path("known_hosts.json.new"), "{").unwrap();
    // Whole, but the file itself is there: an interrupted save.
    fs::write(path("secrets.mrx.new"), vault()).unwrap();
    fs::write(path("secrets.mrx.bak.new"), "MRX").unwrap();
    let (_, read, warnings) = unlock(start(dir.path())).unwrap();
    assert!(read == document);
    assert_eq!(warnings, []);
    assert_eq!(names(dir.path()), ["vault.mrx"]);
}

#[test]
fn changed_open_file_is_a_conflict() {
    let tree = br#"{"version": 1, "nodes": []}"#.as_slice();
    // Changed, new, too long, and a whole file whose rename is missing.
    for (name, content) in [
        ("connections.json", tree),
        ("connections.json.bak", tree),
        ("secrets.mrx", b"anything"),
        ("session.json", b"{"),
        ("connections.json.v1", tree),
        ("known_hosts.json", &vec![b' '; mrx_store::MAX_FILE + 1]),
    ] {
        let (dir, _) = interrupted();
        fs::write(dir.path().join(name), content).unwrap();
        // No data, but it stays until there is an answer.
        fs::write(dir.path().join("session.json.new"), "{").unwrap();
        let before = files(dir.path());
        let no_data = ["session.json.new", "vault.mrx"];
        let expected = before
            .keys()
            .filter(|name| !no_data.contains(&name.as_str()));
        let expected: Vec<_> = expected.cloned().collect();
        for _ in 0..2 {
            let failure = unlock(start(dir.path())).err().expect(name);
            assert!(
                matches!(&failure, UnlockFailure::Conflict { files } if *files == expected),
                "{failure:?}"
            );
            assert!(files(dir.path()) == before, "{name}");
        }
    }
}

/// The master password was turned off elsewhere, a save lost its rename, and then the old
/// vault came back. The `.new` is the only place of that tree.
#[test]
fn a_whole_unfinished_file_is_data() {
    let (dir, _) = vault_folder();
    let new = "connections.json.new";
    fs::write(dir.path().join(new), r#"{"version": 1, "nodes": []}"#).unwrap();
    let before = files(dir.path());
    let failure = unlock(start(dir.path())).err();
    assert!(matches!(failure, Some(UnlockFailure::Conflict { files }) if files == [new]));
    assert!(files(dir.path()) == before);
    // The file of the list, before its rename.
    let (dir, document) = interrupted();
    let path = |name: &str| dir.path().join(name);
    fs::rename(path("connections.json"), path("connections.json.new")).unwrap();
    assert!(unlock(start(dir.path())).unwrap().1 == document);
    assert_eq!(names(dir.path()), ["vault.mrx"]);
}

/// It came while the window was waiting for the password.
#[test]
fn an_open_file_that_appears_is_a_conflict() {
    let (dir, _) = vault_folder();
    let waiting = locked(start(dir.path()));
    let name = "known_hosts.json";
    fs::write(dir.path().join(name), r#"{"version": 1, "hosts": []}"#).unwrap();
    let before = files(dir.path());
    let (waiting, failure) = waiting.unlock(&MASTER.into()).err().unwrap();
    assert!(matches!(failure, UnlockFailure::Conflict { files } if files == [name]));
    assert!(files(dir.path()) == before);
    // Taken away by a person, the same window goes on.
    fs::remove_file(dir.path().join(name)).unwrap();
    assert!(waiting.unlock(&MASTER.into()).is_ok());
}
