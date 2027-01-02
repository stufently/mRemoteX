//! `session.json`: versions 1 and 2 are read, and version 3 has the ends that somebody has seen.

mod samples;

use super::*;
use mrx_core::{Account, Agent, Document, SavedSession, SeenEnd};
use mrx_store::{Sums, vault_from_json, vault_to_json};
use samples::{VERSION_1, version_2, version_3};

fn read(file: &Value) -> SessionState {
    session_from_json(file.to_string().as_bytes()).unwrap()
}

#[test]
fn version_1_is_read() {
    let session = session_from_json(VERSION_1.as_bytes()).unwrap();
    let expected = SessionState {
        tabs: vec![
            SavedTab::Server(node_id(1)),
            SavedTab::Address {
                host: "2001:db8::1".to_owned(),
                port: 2222,
                user: "admin".to_owned(),
            },
            SavedTab::Local("pwsh".to_owned()),
        ],
        active: Some(1),
        expanded: vec![node_id(2)],
        ..SessionState::default()
    };
    assert!(session == expected);
    for session in [session, SessionState::default()] {
        let json = session_to_json(&session).unwrap();
        assert!(session_from_json(&json).unwrap() == session);
    }
}

#[test]
fn version_3_is_read_as_it_was_written() {
    let session = read(&version_3());
    let of_tmux = SavedSession {
        pid: 812,
        start: 1_798_300_000,
        id: 3,
        created: 1_798_300_100,
        name: "billing".to_owned(),
        host: "192.0.2.10".to_owned(),
        port: 22,
        user: "root".to_owned(),
    };
    let tab = SavedTab::Tmux {
        server: node_id(1),
        session: of_tmux,
    };
    assert!(session.tabs[1] == tab);
    assert_eq!(session.folders[&node_id(1)], ["~/billing", "/srv/отчёты"]);
    assert_eq!(session.launch[&Agent::Antigravity], "agy -c");
    let account = |host: &str, port, user: &str| Account {
        host: host.to_owned(),
        port,
        user: user.to_owned(),
    };
    let answer = |account| session.clipboard_answer(&account);
    assert_eq!(answer(account("web-01", 22, "root")), Some(true));
    assert_eq!(answer(account("192.0.2.10", 2222, "admin")), Some(false));

    let seen = SeenEnd {
        server: node_id(1),
        pid: 812,
        start: 1_798_300_000,
        pane: 4,
        stamp: "1798300100000000000".to_owned(),
    };
    assert!(session.seen.len() == 2 && session.seen[0] == seen);

    // Every field, also the spelling of a host.
    let json = session_to_json(&session).unwrap();
    let written: Value = serde_json::from_slice(&json).unwrap();
    assert_eq!(written, version_3());

    // Only a file with a pin has the field: programs up to test.22 refuse it.
    let mut pinned = version_3();
    pinned["pinned"] = json!([{"server": uuid(1), "names": ["billing", "in\u{202e}voices"]}]);
    let with_pins = read(&pinned);
    assert!(with_pins.is_pinned(node_id(1), "in\u{202e}voices"));
    assert!(!with_pins.is_pinned(node_id(2), "billing"));
    let json = session_to_json(&with_pins).unwrap();
    let written: Value = serde_json::from_slice(&json).unwrap();
    assert_eq!(written, pinned);

    // Version 2 is the same without what is new.
    let expected = SessionState {
        seen: Vec::new(),
        ..session
    };
    assert!(read(&version_2()) == expected);
}

/// One tab too much would otherwise cost all that is in a vault.
#[test]
fn what_is_over_a_limit_does_not_damage_a_file() {
    let mut file = version_3();
    let long = "x".repeat(5000);
    file["tabs"][1]["tmux"]["name"] = json!(long);
    let paths: Vec<_> = (0..11).map(|number| format!("~/{number}")).collect();
    file["folders"] = json!([
        {"server": uuid(1), "paths": paths},
        {"server": uuid(2), "paths": [long]},
    ]);
    file["launch"] = json!({"claude": long, "codex": "codex\nrm", "opencode": "opencode -c"});
    let answer = |number| json!({"host": "web", "port": number, "user": "root", "allow": true});
    file["clipboard"] = (1..=1001).map(answer).collect();
    let end = |pane| {
        json!({"server": uuid(1), "pid": 812, "start": 1, "pane": pane,
            "stamp": "1798300100000000000"})
    };
    file["seen"] = (1..=1001).map(end).collect();
    file["seen"][1000]["stamp"] = json!(long);

    file["pinned"] = json!([{"server": uuid(1), "names": [long, "billing", "billing"]}]);

    let document = Document {
        session: read(&file),
        ..Document::default()
    };
    let session = &document.session;
    let SavedTab::Tmux { session: tmux, .. } = &session.tabs[1] else {
        panic!("another tab");
    };
    assert_eq!(tmux.name, long[..256]);
    assert_eq!(session.folders.len(), 1);
    assert_eq!(session.folders[&node_id(1)], paths[..10]);
    assert_eq!(
        session.launch,
        [(Agent::OpenCode, "opencode -c".to_owned())].into()
    );
    assert_eq!(
        (session.clipboard.len(), session.clipboard[0].0.port),
        (1000, 2)
    );
    // The strange one goes first.
    assert_eq!((session.seen.len(), session.seen[0].pane), (1000, 1));

    assert_eq!(session.pinned[&node_id(1)], ["billing"]);

    let json = vault_to_json(&Document::default(), &Sums::new()).unwrap();
    let mut vault: Value = serde_json::from_slice(&json).unwrap();
    vault["session"] = file;
    let (from_vault, _) = vault_from_json(vault.to_string().as_bytes()).unwrap();
    assert!(from_vault == document);
}

#[test]
fn a_strange_session_is_damaged() {
    for (place, value) in [
        ("/tabs/1/tmux/color", json!("hunter2")),
        ("/tabs/1/tmux/pid", json!("hunter2")),
        ("/folders/0/more", json!("hunter2")),
        ("/launch/hunter2", json!("")),
        ("/clipboard/0/allow", json!("hunter2")),
        ("/seen/0/pane", json!("hunter2")),
        ("/seen/0/message", json!("hunter2")),
    ] {
        let mut file = version_3();
        let (parent, field) = place.rsplit_once('/').unwrap();
        file.pointer_mut(parent).unwrap()[field] = value;
        let error = session_from_json(file.to_string().as_bytes());
        let error = error.expect_err(place);
        assert!(matches!(error, FileError::Damaged(_)), "{place}");
        let text = format!("{error} {error:?}");
        assert!(!text.contains("hunter2"), "{text}");
    }
}
