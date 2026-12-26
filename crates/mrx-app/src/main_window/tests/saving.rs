//! Saves that fail, and what the store has to say.

use std::fs;
use std::sync::Mutex;

use mrx_core::{NodeId, SecretKind};
use mrx_ssh::{HostId, HostKeyError};
use mrx_store::{FailingDisk, NoProtector, Warning};
use russh::keys::PublicKey;

use super::files::files;
use super::fixture::open_with;
use super::*;
use crate::saver::{End, News};

const LONG: Duration = Duration::from_secs(20);
// A throwaway key made by ssh-keygen for the tests.
const KEY: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGpnSqGzP4EPyUDUUowHRP8st1P1BC/dpHI+wYwZiXo+";

impl Fixture {
    fn wait_for_the_saver(&self, cx: &mut TestAppContext) {
        let start = Instant::now();
        let workspace = self.workspace(cx).unwrap();
        cx.run_until_parked();
        while workspace.read_with(cx, |workspace, _| workspace.is_saving()) {
            assert!(start.elapsed() < LONG, "timed out");
            std::thread::sleep(Duration::from_millis(5));
            cx.run_until_parked();
        }
    }

    fn is_unsaved(&self, cx: &mut TestAppContext) -> bool {
        self.wait_for_the_saver(cx);
        let workspace = self.workspace(cx).unwrap();
        let unsaved = workspace.read_with(cx, |workspace, _| workspace.unsaved().cloned());
        let texts = self.texts(cx);
        assert_eq!(
            texts.contains("Changes are not saved: "),
            unsaved.is_some(),
            "{texts}"
        );
        unsaved.is_some_and(|text| texts.contains(&*text))
    }

    fn trust(&self, host: &str, cx: &mut TestAppContext) -> Result<(), HostKeyError> {
        let key = PublicKey::from_openssh(KEY).unwrap();
        let trusted = self.keys(cx).trust(&HostId::new(host, 22), &key);
        cx.run_until_parked();
        trusted
    }
}

#[gpui_kit::test]
async fn failed_save_stays_visible_until_a_save_works(cx: &mut TestAppContext) {
    let disk = Arc::new(Mutex::new(FailingDisk::new::<String>([])));
    let of_store = disk.clone();
    let dir = tempfile::tempdir().unwrap();
    let start = open_with(dir.path().into(), move || {
        mrx_store::open_on(Box::new(of_store.clone()), Arc::new(NoProtector))
    });
    let fixture = Fixture::open(dir, start, cx).await;
    fixture.wait_for_an_answer(cx);
    assert!(!fixture.is_unsaved(cx));
    *disk.lock().unwrap() = FailingDisk::new::<String>([]).stop_after(0);
    for name in ["a", "b"] {
        fixture.add_server(name, cx);
        assert!(fixture.is_unsaved(cx));
    }
    fixture.click("save-again", cx);
    assert!(fixture.is_unsaved(cx));
    *disk.lock().unwrap() = FailingDisk::new::<String>([]);
    fixture.click("save-again", cx);
    assert!(!fixture.is_unsaved(cx) && !fixture.has("save-again", cx));
    let saved = mrx_store::Disk::read(&*disk.lock().unwrap(), "connections.json");
    let saved = String::from_utf8(saved.unwrap().unwrap()).unwrap();
    assert!(
        saved.contains("\"a\"") && saved.contains("\"b\""),
        "{saved}"
    );
}

#[gpui_kit::test]
async fn outside_change_offers_restart(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("connections.json");
    let theirs = r#"{"version":1,"nodes":[]}"#;
    let fixture = Fixture::with_folder(dir, cx).await;
    fs::write(&path, theirs).unwrap();
    fixture.add_server("mine", cx);
    assert!(fixture.is_unsaved(cx));
    let texts = fixture.texts(cx);
    assert!(texts.contains("has changed connections.json"), "{texts}");
    assert!(fixture.has("restart", cx) && !fixture.has("save-again", cx));
    assert_eq!(fs::read_to_string(&path).unwrap(), theirs);
    // A click that was meant for what was there before.
    for id in ["keep-mine", "restart"] {
        fixture.click(id, cx);
    }
    assert!(fixture.is_unsaved(cx) && !fixture.is_gone(cx));
    fixture.choose("keep-mine", cx);
    fixture.wait_for_the_saver(cx);
    assert!(!fixture.is_unsaved(cx));
    let dir = fixture.dir.path();
    let theirs_is_kept = files(dir)
        .into_values()
        .any(|file| file == theirs.as_bytes());
    assert!(theirs_is_kept, "{:?}", files(dir).keys());
    assert!(fs::read_to_string(&path).unwrap().contains("mine"));
}

/// A key of a server that somebody has removed must not come back.
#[gpui_kit::test]
async fn host_keys_from_outside_leave_only_a_restart(cx: &mut TestAppContext) {
    for (name, expected) in [
        ("known_hosts.json", "has changed known_hosts.json"),
        ("known_hosts.json.bak", "there is known_hosts.json.bak"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name);
        let fixture = Fixture::with_folder(dir, cx).await;
        fs::write(&path, r#"{"version":1,"hosts":[]}"#).unwrap();
        assert!(fixture.trust("web-01", cx).is_err());
        let texts = fixture.texts(cx);
        assert!(texts.contains(expected), "{texts}");
        assert!(!fixture.has("keep-mine", cx) && !fixture.has("save-again", cx));
        fixture.choose("restart", cx);
        assert!(fixture.is_gone(cx));
        assert_eq!(fixture.end.finish(LONG), End::Restart);
        // The next program can have the folder.
        let again = mrx_store::open(fixture.dir.path(), Arc::new(NoProtector));
        assert!(again.is_ok(), "{:?}", again.err());
    }
}

#[gpui_kit::test]
async fn a_saved_key_can_bring_a_warning(cx: &mut TestAppContext) {
    let (dir, elsewhere) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let target = elsewhere.path().join("keys");
    fs::write(&target, r#"{"version":1,"hosts":[]}"#).unwrap();
    let link = dir.path().join("known_hosts.json");
    // A second name of the file. Windows lets everybody make one.
    fs::hard_link(&target, link).unwrap();
    let fixture = Fixture::with_folder(dir, cx).await;
    fixture.trust("web-01", cx).unwrap();
    let texts = fixture.texts(cx);
    assert!(texts.contains("was a link to another place"), "{texts}");
}

#[gpui_kit::test]
async fn every_warning_is_shown_until_it_is_read(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, news) = Fixture::with_jobs(dir, cx).await;
    fixture.add_server("web-01", cx);
    jobs.next().unwrap().send(Ok(())).unwrap();
    let workspace = fixture.workspace(cx).unwrap();
    let server: NodeId =
        workspace.read_with(cx, |workspace, _| workspace.document.tree.find("web-01")[0]);
    let name = |name: &str| name.to_owned();
    let warnings = vec![
        Warning::NotDeleted(name("left.new")),
        Warning::OpenFileLeft(name("connections.json")),
        Warning::OldPasswordLeft(name("vault.mrx.bak")),
        Warning::LinkRemoved(name("session.json")),
        Warning::SecretMissing(server, SecretKind::Password),
        Warning::SecretsUnreadable,
    ];
    // Twice: the same warning comes with every save.
    for _ in 0..2 {
        news.send(News::Warnings(warnings.clone())).unwrap();
    }
    let expected = [
        "left.new is left from an interrupted save",
        "connections.json can still be read without the master password",
        "The former master password still opens vault.mrx.bak",
        "session.json was a link",
        "missing: “web-01” (password)",
        "Windows cannot open the saved passwords",
    ];
    let texts = fixture.texts(cx);
    for part in expected {
        assert_eq!(texts.matches(part).count(), 1, "{part}: {texts}");
    }
    fixture.click("new-secrets", cx);
    jobs.next().unwrap().send(Ok(())).unwrap();
    let texts = fixture.texts(cx);
    assert!(
        !texts.contains(expected[5]) && texts.contains(expected[4]),
        "{texts}"
    );
    for part in &expected[..5] {
        assert!(fixture.texts(cx).contains(part), "{part}");
        fixture.window(cx, |window, cx| window.click(("warning-read", 0usize), cx));
    }
    let texts = fixture.texts(cx);
    assert!(expected.iter().all(|part| !texts.contains(part)), "{texts}");
}
