//! Damaged files with the password where it does not belong. A reader that quotes what it has
//! found would show it.

use mrx_store::{
    Content, DataKey, KeyProtector as _, KeySlot, connections_from_json, known_hosts_from_json,
    seal, secrets_from_json, session_from_json, vault_from_json,
};

use super::super::files::{MASTER, vault_with};
use super::super::*;
use super::window::{Account, open_folder, texts};
use super::{SECRET, tell};

/// The window with each of these files in a folder of its own, which nobody looks at later.
pub async fn run(cx: &mut TestAppContext) {
    let wrong_type = |field: &str| format!(r#"{{"version":1,"{field}":"{SECRET}"}}"#);
    let unknown_field = format!(r#"{{"version":1,"{SECRET}":[]}}"#);
    let bad_key = format!(
        r#"{{"version":1,"hosts":[{{"host":"web-01","port":22,"key":"ssh-ed25519 {SECRET}"}}]}}"#
    );
    let bad_origin = format!(
        r#"{{"version":2,"nodes":[{{"type":"foreign","origin":{{"from":"{SECRET}","key":"1"}}}}]}}"#
    );
    let files = [
        ("connections.json", wrong_type("nodes")),
        ("connections.json", unknown_field.clone()),
        ("connections.json", bad_origin),
        ("session.json", wrong_type("tabs")),
        ("known_hosts.json", wrong_type("hosts")),
        ("known_hosts.json", bad_key),
        ("settings.json", wrong_type("theme")),
        ("secrets.mrx", wrong_type("secrets")),
        ("vault.mrx", wrong_type("connections")),
        ("vault.mrx", unknown_field),
    ];
    for (name, json) in files {
        tell_errors(json.as_bytes());
        let content = match name {
            "secrets.mrx" => secrets_with(json.as_bytes()),
            "vault.mrx" => vault_with(json.as_bytes()),
            _ => json.into_bytes(),
        };
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(name), content).unwrap();
        let fixture = open_folder(dir, cx).await;
        if name == "vault.mrx" {
            // The password of the servers is not the one of this vault.
            fixture.enter(SECRET, cx);
            fixture.wait_for_an_answer(cx);
            let shown = texts("damaged", &fixture, cx);
            assert!(shown.contains(strings::WRONG_PASSWORD));
            fixture.enter(MASTER, cx);
            fixture.wait_for_an_answer(cx);
        }
        let shown = texts("damaged", &fixture, cx);
        let expected = match name {
            "settings.json" => "settings.json is damaged",
            "known_hosts.json" if fixture.is_open(cx) => "no valid key for",
            "vault.mrx" => "vault.mrx, your encrypted data, is damaged",
            _ => "cannot be read",
        };
        assert!(shown.contains(expected), "{name} is not called damaged");
    }
}

/// What the store says to the program, whatever the window makes of it.
fn tell_errors(json: &[u8]) {
    let errors = [
        connections_from_json(json).err(),
        session_from_json(json).err(),
        known_hosts_from_json(json).err(),
        secrets_from_json(json).err(),
        vault_from_json(json).err(),
    ];
    for error in errors.into_iter().flatten() {
        tell("damaged", format!("{error} {error:?}"));
    }
}

/// A whole `secrets.mrx` of this account, whatever is in it.
fn secrets_with(json: &[u8]) -> Vec<u8> {
    let key = DataKey::random().unwrap();
    let blob = Account.protect(key.expose()).unwrap();
    seal(Content::Secrets, &KeySlot::Dpapi { blob }, &key, json).unwrap()
}
