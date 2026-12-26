//! A change of the master password and the saves and the end of the program around it.

use std::sync::Mutex;

use mrx_store::{FailingDisk, NoProtector, Part, Warning};
use secrecy::ExposeSecret as _;

use super::super::closing::CLOSE_LIMIT;
use super::files::{MASTER, files, folder};
use super::fixture::open_with;
use super::*;
use crate::saver::{Changed, ExtraInfo, MasterChange, NotChanged, NotSaved};
use crate::settings::{self, Kind};

const NEW: &str = "another long password";

/// The program goes on, saves into the vault, and the password opens it at the next start.
#[gpui_kit::test]
async fn the_document_is_saved_before_and_after(cx: &mut TestAppContext) {
    let fixture = Fixture::with_folder(folder(), cx).await;
    fixture.add_server("just-before", cx);
    fixture.master(Kind::TurnOn, cx);
    fixture.agree(cx);
    fixture.type_into("master-new", NEW, cx);
    fixture.type_into("master-again", NEW, cx);
    fixture.press("enter", cx);
    fixture.wait_for_the_change(cx);
    fixture.add_server("just-after", cx);
    let start = Instant::now();
    while !fixture.close(cx) {
        assert!(start.elapsed() < Duration::from_secs(20), "timed out");
        std::thread::sleep(Duration::from_millis(5));
        if fixture.is_gone(cx) {
            break;
        }
    }
    let Fixture { dir, end, .. } = fixture;
    assert_eq!(end.finish(Duration::from_secs(20)), crate::saver::End::Done);
    let Ok(mrx_store::Opened::Locked(locked)) = mrx_store::open(dir.path(), Arc::new(NoProtector))
    else {
        panic!("it does not ask");
    };
    let (_, document, _) = locked.unlock(&NEW.into()).ok().unwrap();
    for name in ["just-before", "just-after"] {
        assert_eq!(document.tree.find(name).len(), 1, "{name}");
    }
}

/// The key takes seconds, and each one 128 MiB.
#[gpui_kit::test]
async fn a_change_is_started_once(cx: &mut TestAppContext) {
    let (fixture, jobs, _news) = Fixture::with_jobs(folder(), cx).await;
    let workspace = fixture.workspace(cx).unwrap();
    let dialog = fixture.window(cx, |window, cx| {
        settings::open_master(Kind::TurnOn, workspace, window, cx)
    });
    let extra = jobs.extra_files().unwrap();
    extra.send(Ok(ExtraInfo::default())).unwrap();
    cx.run_until_parked();
    fixture.agree(cx);
    fixture.type_into("master-new", NEW, cx);
    fixture.type_into("master-again", NEW, cx);
    fixture.press("enter", cx);
    assert_eq!(fixture.typed(&dialog, cx), 0, "at once");
    fixture.press("ctrl-z", cx);
    assert_eq!(fixture.typed(&dialog, cx), 0, "undo brings it back");
    let (first, change, answer) = jobs.master().unwrap();
    assert!(matches!(&first[..], [Part::Connections { .. }]));
    let MasterChange::TurnOn { new, .. } = change else {
        panic!("another change");
    };
    assert_eq!(new.expose_secret(), NEW);
    // Nothing of this starts it again or hides it.
    fixture.press("enter", cx);
    fixture.click("master-submit", cx);
    fixture.click("master-cancel", cx);
    fixture.press("escape", cx);
    assert!(fixture.has("master-submit", cx) && jobs.master().is_none());
    fixture.window(cx, |window, cx| {
        dialog.update(cx, |dialog, cx| dialog.submit_this(MASTER, window, cx));
    });
    assert_eq!(fixture.typed(&dialog, cx), MASTER.len() * 3, "it was sent");
    let second = MasterChange::TurnOff { old: MASTER.into() };
    fixture.workspace(cx).unwrap().update(cx, |workspace, cx| {
        workspace.change_master(second, cx);
    });
    assert!(jobs.master().is_none());

    // Closing waits for it, and says what is at stake.
    assert!(!fixture.close(cx));
    cx.executor().advance_clock(CLOSE_LIMIT);
    cx.run_until_parked();
    assert!(fixture.has("close-anyway", cx));
    let texts = fixture.texts(cx);
    assert!(texts.contains(strings::MASTER_NOT_CHANGED_YET), "{texts}");
    let changed = Changed {
        is_on: true,
        result: Ok(Vec::new()),
    };
    assert!(answer.send(changed).is_ok());
    assert!(fixture.is_gone(cx));
}

/// Somebody closes the window meanwhile and would believe that it has worked.
#[gpui_kit::test]
async fn a_failed_change_keeps_the_window_open(cx: &mut TestAppContext) {
    let failed = NotSaved::Failed("vault.mrx cannot be written: the disk is full".into());
    let left = Warning::OpenFileLeft("connections.json".into());
    for (result, expected) in [
        (Err(NotChanged::Store(failed)), "the disk is full"),
        (Err(NotChanged::NoMemory), "128 MB"),
        (
            Err(NotChanged::Store(NotSaved::RestartNeeded)),
            "interrupted",
        ),
        (Ok(vec![left]), "without the master password"),
    ] {
        let (fixture, jobs, _news) = Fixture::with_jobs(folder(), cx).await;
        let workspace = fixture.workspace(cx).unwrap();
        let dialog = fixture.window(cx, |window, cx| {
            settings::open_master(Kind::TurnOff, workspace, window, cx)
        });
        fixture.type_into("master-old", MASTER, cx);
        fixture.press("enter", cx);
        let (_, _, answer) = jobs.master().unwrap();
        assert!(!fixture.close(cx));
        let is_on = result.is_err();
        assert!(answer.send(Changed { is_on, result }).is_ok());
        assert!(!fixture.is_gone(cx), "{expected}");
        let texts = fixture.texts(cx);
        assert!(texts.contains(expected), "{texts}");
        assert_eq!(fixture.typed(&dialog, cx), 0);
        assert_eq!(fixture.is_on(cx), is_on);
        let restart = expected == "interrupted";
        assert_eq!(fixture.has("restart", cx), restart);
        assert!(!restart || !fixture.has_dialog(cx), "it is in the way");
    }
}

/// The password must encrypt what the user sees, not what was saved before.
#[gpui_kit::test]
async fn nothing_begins_after_a_failed_save(cx: &mut TestAppContext) {
    let disk = Arc::new(Mutex::new(FailingDisk::new::<String>([])));
    let of_store = disk.clone();
    let dir = tempfile::tempdir().unwrap();
    let start = open_with(dir.path().into(), move || {
        mrx_store::open_on(Box::new(of_store.clone()), Arc::new(NoProtector))
    });
    let fixture = Fixture::open(dir, start, cx).await;
    fixture.wait_for_an_answer(cx);
    let vault = |disk: &Mutex<FailingDisk>| {
        // A disk that has stopped does not answer.
        let vault = mrx_store::Disk::read(&*disk.lock().unwrap(), "vault.mrx");
        vault.ok().flatten()
    };
    // The disk is full, later there is room again. The save for the change is the second try.
    fixture.master(Kind::TurnOn, cx);
    fixture.agree(cx);
    *disk.lock().unwrap() = FailingDisk::new::<String>([]).stop_after(0);
    fixture.add_server("unsaved", cx);
    for works in [false, true] {
        if works {
            *disk.lock().unwrap() = FailingDisk::new::<String>([]);
        }
        fixture.type_into("master-new", NEW, cx);
        fixture.type_into("master-again", NEW, cx);
        fixture.press("enter", cx);
        fixture.wait_for_the_change(cx);
        let texts = fixture.texts(cx);
        let refused = texts.contains("your last changes could not be saved");
        assert_eq!(refused, !works, "{texts}");
        assert_eq!(texts.contains("Changes are not saved"), !works, "{texts}");
        assert_eq!(fixture.is_on(cx), works);
        assert_eq!(vault(&disk).is_some(), works);
    }
    let sealed = vault(&disk).unwrap();
    let opened = tempfile::tempdir().unwrap();
    std::fs::write(opened.path().join("vault.mrx"), sealed).unwrap();
    let Ok(mrx_store::Opened::Locked(locked)) =
        mrx_store::open(opened.path(), Arc::new(NoProtector))
    else {
        panic!("it does not ask");
    };
    let (_, document, _) = locked.unlock(&NEW.into()).ok().unwrap();
    assert_eq!(document.tree.find("unsaved").len(), 1);
}

/// The file is not what this program has written. The window has the way on.
#[gpui_kit::test]
async fn files_from_outside_stop_the_change(cx: &mut TestAppContext) {
    let fixture = Fixture::with_folder(folder(), cx).await;
    fixture.master(Kind::TurnOn, cx);
    fixture.agree(cx);
    let theirs = r#"{"version":1,"nodes":[]}"#;
    std::fs::write(fixture.dir.path().join("connections.json"), theirs).unwrap();
    let before = files(fixture.dir.path());
    fixture.type_into("master-new", NEW, cx);
    fixture.type_into("master-again", NEW, cx);
    fixture.press("enter", cx);
    fixture.wait_for_the_change(cx);
    assert!(!fixture.is_on(cx) && !fixture.has_dialog(cx));
    assert_eq!(files(fixture.dir.path()), before);
    let texts = fixture.texts(cx);
    assert!(
        texts.contains("The master password was not changed"),
        "{texts}"
    );
    assert!(fixture.has("restart", cx) && fixture.has("keep-mine", cx));
}
