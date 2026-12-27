//! What a change of the master password makes untrue goes from the screen.

use mrx_core::SecretKind;
use mrx_store::Warning;

use super::files::{MASTER, folder};
use super::*;
use crate::saver::tests::Jobs;
use crate::saver::{Changed, MasterChange, NotChanged, NotSaved};
use crate::workspace::Workspace;

const OTHER_VAULT: &str = "vault.mrx.outside-1";

/// Only the answer says what has happened.
fn change(
    fixture: &Fixture,
    jobs: &Jobs,
    is_on: bool,
    result: Result<Vec<Warning>, NotChanged>,
    cx: &mut TestAppContext,
) {
    end(fixture, jobs, Changed::new(is_on, result), cx);
}

fn end(fixture: &Fixture, jobs: &Jobs, changed: Changed, cx: &mut TestAppContext) {
    let workspace = fixture.workspace(cx).unwrap();
    workspace.update(cx, |workspace, cx| {
        workspace.change_master(MasterChange::TurnOff { old: MASTER.into() }, cx);
    });
    let (.., answer) = jobs.master().unwrap();
    assert!(answer.send(changed).is_ok());
    cx.run_until_parked();
}

#[gpui_kit::test]
async fn a_change_removes_the_warnings_that_it_makes_untrue(cx: &mut TestAppContext) {
    let (fixture, jobs, _news) = Fixture::with_jobs(folder(), cx).await;
    let workspace = fixture.workspace(cx).unwrap();
    fixture.add_server("web-02", cx);
    jobs.next().unwrap().send(Ok(())).unwrap();
    let server = workspace.read_with(cx, |workspace, _| workspace.document.tree.find("web-02")[0]);
    let open_left = || Warning::OpenFileLeft("connections.json".into());
    let still_open = || Warning::StillOpen(vec!["session.json".into()]);
    let not_deleted = |name: &str| Warning::NotDeleted(name.into());
    let old_password = |name: &str| Warning::OldPasswordLeft(name.into());
    // The content is elsewhere, and the password is missing, whatever happens here.
    let always = [
        Warning::LinkRemoved("session.json".into()),
        Warning::SecretMissing(server, SecretKind::Password),
    ];
    let others = [
        Warning::SecretsUnreadable,
        open_left(),
        still_open(),
        old_password("vault.mrx.bak"),
        old_password("vault.mrx.v1"),
        old_password("vault.mrx.v1.new"),
        old_password(OTHER_VAULT),
        not_deleted("secrets.mrx.new"),
        not_deleted("vault.mrx.new"),
        not_deleted("vault.mrx.bak.new"),
        not_deleted("vault.mrx.v1.new"),
    ];
    let new = Warning::LinkRemoved("vault.mrx".into());
    for (was_on, is_on, stay) in [
        (
            false,
            true,
            vec![old_password(OTHER_VAULT), not_deleted("vault.mrx.bak.new")],
        ),
        (
            true,
            true,
            vec![open_left(), still_open(), not_deleted("secrets.mrx.new")],
        ),
        (true, false, vec![old_password(OTHER_VAULT)]),
    ] {
        change(&fixture, &jobs, was_on, Ok(Vec::new()), cx);
        let all: Vec<_> = always.iter().chain(&others).cloned().collect();
        let set = |workspace: &mut Workspace, _: &mut Context<Workspace>| {
            workspace.warnings = all.clone();
        };
        workspace.update(cx, set);
        let failed = NotChanged::Store(NotSaved::Failed("the disk is full".into()));
        change(&fixture, &jobs, was_on, Err(failed), cx);
        let now = |cx: &TestAppContext| workspace.read_with(cx, |this, _| this.warnings.clone());
        assert_eq!(now(cx), all, "nothing was changed");

        change(&fixture, &jobs, is_on, Ok(vec![new.clone()]), cx);
        let expected: Vec<_> = always.iter().chain(&stay).chain([&new]).cloned().collect();
        assert_eq!(now(cx), expected, "{was_on} -> {is_on}");
    }
}

/// The same file can be left again.
#[gpui_kit::test]
async fn a_change_adds_its_own_warnings(cx: &mut TestAppContext) {
    let (fixture, jobs, _news) = Fixture::with_jobs(folder(), cx).await;
    let left = vec![Warning::OpenFileLeft("connections.json".into())];
    change(&fixture, &jobs, true, Ok(left.clone()), cx);
    let text = "can still be read without the master password";
    assert!(fixture.texts(cx).contains(text));
    change(&fixture, &jobs, false, Ok(Vec::new()), cx);
    assert!(!fixture.texts(cx).contains(text), "it is the only file now");
    change(&fixture, &jobs, true, Ok(left), cx);
    assert!(fixture.texts(cx).contains(text));
}

/// Each try deletes what the one before has left, so only the last list is true.
#[gpui_kit::test]
async fn a_second_failure_names_only_what_is_left_now(cx: &mut TestAppContext) {
    let (fixture, jobs, _news) = Fixture::with_jobs(folder(), cx).await;
    for name in ["connections.json", "session.json"] {
        let failed = NotChanged::Store(NotSaved::Failed("the disk is full".into()));
        let changed = Changed {
            still_open: vec![name.into()],
            ..Changed::new(true, Err(failed))
        };
        end(&fixture, &jobs, changed, cx);
        let workspace = fixture.workspace(cx).unwrap();
        let warnings = workspace.read_with(cx, |this, _| this.warnings.clone());
        assert_eq!(warnings, [Warning::StillOpen(vec![name.into()])]);
    }
}
