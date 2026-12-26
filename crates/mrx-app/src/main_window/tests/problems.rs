//! Files that are not as expected: the program chooses nothing itself.

use std::fs;

use mrx_store::{Content, DataKey, Kdf, seal, wrap_with_password};

use super::files::{MASTER, NAMES, files, folder, vault};
use super::*;

const DAMAGED: &str = "{ damaged";

/// Files with their content, the choices, and parts of the text.
type Case<'a> = (&'a [(&'a str, &'a str)], &'a [&'a str], &'a [&'a str]);

/// The question has the ids of these buttons, and of no other one.
pub fn assert_choices(fixture: &Fixture, choices: &[&str], cx: &mut TestAppContext) {
    let all = [
        "use-copy",
        "start-without",
        "start-over",
        "delete-and-start-over",
        "use-open-files",
        "use-vault",
        "open-again",
    ];
    for id in all {
        assert_eq!(fixture.has(id, cx), choices.contains(&id), "{id}");
    }
    assert!(fixture.has("refuse", cx) && !fixture.is_open(cx));
}

/// Enter closes the program, and the folder is as before.
pub fn assert_default_is_close(fixture: &Fixture, cx: &mut TestAppContext) {
    let before = files(fixture.dir.path());
    fixture.press("enter", cx);
    assert!(fixture.is_gone(cx));
    assert_eq!(files(fixture.dir.path()), before);
}

#[gpui_kit::test]
async fn damaged_file_asks_before_using_the_copy(cx: &mut TestAppContext) {
    let damaged = || {
        let dir = folder();
        fs::write(dir.path().join("connections.json"), DAMAGED).unwrap();
        dir
    };
    let dir = damaged();
    let before = files(dir.path());
    let fixture = Fixture::with_folder(dir, cx).await;
    assert_choices(&fixture, &["use-copy", "start-without"], cx);
    let texts = fixture.texts(cx);
    assert!(texts.contains("connections.json cannot be read"), "{texts}");
    assert!(texts.contains("connections.json.bak, changed: "), "{texts}");
    assert!(!texts.contains("changed: unknown"), "{texts}");
    assert_eq!(files(fixture.dir.path()), before);
    // The second click of a double click.
    fixture.click("start-without", cx);
    fixture.wait_for_an_answer(cx);
    assert_eq!(files(fixture.dir.path()), before);
    assert_default_is_close(&fixture, cx);

    // The copy is from before the server was added.
    let fixture = Fixture::with_folder(damaged(), cx).await;
    fixture.choose("use-copy", cx);
    fixture.wait_for_an_answer(cx);
    assert_eq!(fixture.servers(cx), 0);
    let nodes = fixture.workspace(cx).unwrap();
    let nodes = nodes.read_with(cx, |workspace, _| {
        workspace.document.tree.find(NAMES[0]).len()
    });
    assert_eq!(nodes, 1);

    let fixture = Fixture::with_folder(damaged(), cx).await;
    fixture.choose("start-without", cx);
    fixture.wait_for_an_answer(cx);
    assert_eq!(fixture.servers(cx), 0);
    let dir = fixture.dir.path();
    let kept = files(dir)
        .into_values()
        .any(|file| file == DAMAGED.as_bytes());
    assert!(kept, "{:?}", files(dir).keys());
}

#[gpui_kit::test]
async fn files_that_need_a_person_are_left_alone(cx: &mut TestAppContext) {
    let good = r#"{"version":1,"hosts":[]}"#;
    let both = &["use-copy", "start-without"][..];
    let cases: [Case; 4] = [
        (
            &[("known_hosts.json", DAMAGED)],
            &["start-without"],
            &["known_hosts.json cannot be read", "all servers are unknown"],
        ),
        (
            &[("connections.json", DAMAGED), ("known_hosts.json", "")],
            &["start-without"],
            &["connections.json cannot be read"],
        ),
        (
            &[("known_hosts.json.bak", good)],
            both,
            &[
                "known_hosts.json is missing",
                "known_hosts.json.bak, changed",
            ],
        ),
        (
            &[
                ("known_hosts.json", DAMAGED),
                ("known_hosts.json.bak", good),
            ],
            both,
            &[
                "known_hosts.json cannot be read",
                "known_hosts.json.bak, changed",
            ],
        ),
    ];
    for (written, choices, expected) in cases {
        let dir = tempfile::tempdir().unwrap();
        for (name, content) in written {
            fs::write(dir.path().join(name), content).unwrap();
        }
        let before = files(dir.path());
        let fixture = Fixture::with_folder(dir, cx).await;
        assert_choices(&fixture, choices, cx);
        let texts = fixture.texts(cx);
        for part in expected {
            assert!(texts.contains(part), "{part}: {texts}");
        }
        assert_eq!(files(fixture.dir.path()), before);
        assert_default_is_close(&fixture, cx);
    }
}

/// "No keys yet" would make every changed key look like a new server.
#[gpui_kit::test]
async fn a_file_that_cannot_be_read_opens_nothing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    // Not even an administrator can read this as a file.
    fs::create_dir(dir.path().join("known_hosts.json")).unwrap();
    let fixture = Fixture::with_folder(dir, cx).await;
    assert_choices(&fixture, &["open-again"], cx);
    let texts = fixture.texts(cx);
    assert!(texts.contains("known_hosts.json cannot be used"), "{texts}");
}

#[gpui_kit::test]
async fn newer_file_offers_only_close(cx: &mut TestAppContext) {
    let open = tempfile::tempdir().unwrap();
    fs::write(open.path().join("session.json"), r#"{"version":7}"#).unwrap();
    let fixture = Fixture::with_folder(open, cx).await;
    assert_choices(&fixture, &[], cx);
    let texts = fixture.texts(cx);
    for part in ["session.json", "newer version", "format 7"] {
        assert!(texts.contains(part), "{part}: {texts}");
    }
    assert_default_is_close(&fixture, cx);

    // Only the right password shows what is in a vault.
    let dir = vault();
    let key = DataKey::random().unwrap();
    let slot = wrap_with_password(&key, &MASTER.into(), Kdf::MIN).unwrap();
    let newer = seal(Content::Vault, &slot, &key, br#"{"version":7}"#).unwrap();
    fs::write(dir.path().join("vault.mrx"), newer).unwrap();
    let fixture = Fixture::with_folder(dir, cx).await;
    fixture.enter(MASTER, cx);
    fixture.wait_for_an_answer(cx);
    assert_choices(&fixture, &[], cx);
    let texts = fixture.texts(cx);
    for part in ["vault.mrx", "newer version", "format 7"] {
        assert!(texts.contains(part), "{part}: {texts}");
    }
    assert_default_is_close(&fixture, cx);
}
