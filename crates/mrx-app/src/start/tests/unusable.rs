//! Folders that need a person. The window cannot ask yet, so nothing connects.

use mrx_store::Kdf;
use tempfile::TempDir;

use super::*;

/// A name and what is in the file.
type Written<'a> = (&'a str, &'a str);

/// What the window says about this folder. The folder must stay as it is.
fn unusable(dir: &TempDir) -> String {
    let before = files(dir.path());
    let (data, end) = open(&runtime(), Some(dir.path().into()), no_error).unwrap();
    let Data::Opened(Err(text)) = data else {
        panic!("it connects");
    };
    assert!(end.unwrap().finish(LONG));
    assert_eq!(files(dir.path()), before, "{text}");
    text
}

#[test]
fn files_that_need_a_person_are_left_alone() {
    let cases: [(&[Written], &[&str]); 5] = [
        (
            &[("known_hosts.json", "{ damaged")],
            &["known_hosts.json is damaged"],
        ),
        (
            &[("connections.json", "{ damaged"), ("known_hosts.json", "")],
            &["connections.json is damaged"],
        ),
        (
            &[("known_hosts.json.bak", &prototype(KEY))],
            &["known_hosts.json is missing", "known_hosts.json.bak"],
        ),
        (
            &[
                ("known_hosts.json", "{ damaged"),
                ("known_hosts.json.bak", &prototype(KEY)),
            ],
            &["known_hosts.json is damaged", "known_hosts.json.bak"],
        ),
        (
            &[("session.json", r#"{"version":7}"#)],
            &["session.json", "newer version", "format 7"],
        ),
    ];
    for (written, expected) in cases {
        let dir = tempfile::tempdir().unwrap();
        for (name, content) in written {
            fs::write(dir.path().join(name), content).unwrap();
        }
        let text = unusable(&dir);
        for part in expected {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert!(text.contains("does not connect"), "{text}");
        assert!(text.contains(dir.path().to_str().unwrap()), "{text}");
    }
}

#[test]
fn a_bad_key_in_the_list_stops_connections() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("known_hosts.json");
    fs::write(&path, prototype("ssh-ed25519 AAAA")).unwrap();
    let text = unusable(&dir);
    assert!(text.contains("no valid key for web-01, port 22"), "{text}");
    assert!(text.contains(path.to_str().unwrap()), "{text}");
}

#[test]
fn a_master_password_stops_connections() {
    let dir = tempfile::tempdir().unwrap();
    let opened = mrx_store::open(dir.path(), Arc::new(NoProtector)).unwrap();
    let Opened::Ready(mut store, ..) = opened else {
        panic!("a new folder");
    };
    let set = store.set_master_password_with(&"correct horse".into(), &[], Kdf::MIN);
    assert!(set.is_ok());
    drop(store);
    let text = unusable(&dir);
    assert!(text.contains("master password"), "{text}");
}

/// "No keys yet" would make every changed key look like a new server.
#[test]
fn a_file_that_cannot_be_read_stops_connections() {
    let dir = tempfile::tempdir().unwrap();
    // Not even an administrator can read this as a file.
    fs::create_dir(dir.path().join("known_hosts.json")).unwrap();
    let (data, _end) = open(&runtime(), Some(dir.path().into()), no_error).unwrap();
    let Data::Opened(Err(text)) = data else {
        panic!("it connects");
    };
    assert!(text.contains("known_hosts.json cannot be used"), "{text}");
}

/// The name comes from a file that somebody else can have written.
#[test]
fn a_name_in_the_list_cannot_reorder_the_message() {
    let dir = tempfile::tempdir().unwrap();
    let list = prototype("ssh-ed25519 AAAA").replace("web-01", "web\u{202e}10-\u{200b}");
    fs::write(dir.path().join("known_hosts.json"), list).unwrap();
    let text = unusable(&dir);
    assert!(text.contains("web\u{fffd}10-\u{fffd}, port 22"), "{text:?}");
}
