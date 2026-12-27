//! An import and the disk: one save for all of it, or nothing has happened.

use mrx_core::SecretKind;

use super::*;
use crate::saver::NotSaved;
use crate::saver::tests::Jobs;

const TOO_LARGE: &str = "connections.json would be too large";

fn too_large() -> NotSaved {
    NotSaved::Failed(TOO_LARGE.to_owned())
}

/// The import is in the tree and waits for the disk.
async fn sent(cx: &mut TestAppContext) -> (Fixture, Jobs) {
    let (fixture, jobs) = with_jobs(cx).await;
    send(&fixture, cx);
    (fixture, jobs)
}

async fn with_jobs(cx: &mut TestAppContext) -> (Fixture, Jobs) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, news) = Fixture::with_jobs(dir, cx).await;
    // It would end the wait for news.
    std::mem::forget(news);
    (fixture, jobs)
}

fn send(fixture: &Fixture, cx: &mut TestAppContext) {
    fixture.import(STANDARD, cx);
    fixture.choose("import-submit", cx);
}

/// All saves that wait, and no more than these.
fn refuse_all(jobs: &Jobs, number: usize, cx: &mut TestAppContext) {
    let waiting: Vec<_> = (0..number).map(|_| jobs.next().unwrap()).collect();
    assert!(jobs.next().is_none());
    for job in waiting {
        job.send(Err(too_large())).unwrap();
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
async fn an_import_is_one_save(cx: &mut TestAppContext) {
    let (fixture, jobs) = sent(cx).await;
    fixture.shows(&[strings::IMPORTING], cx);
    fixture.press("escape", cx);
    fixture.choose("import-close", cx);
    assert!(fixture.has_dialog(cx), "nobody knows yet how it ends");
    jobs.next().unwrap().send(Ok(())).unwrap();
    cx.run_until_parked();
    assert!(jobs.next().is_none());
    fixture.shows(&["Added: 1 folder, 2 servers", "Greyed out: 1 RDP"], cx);
    assert!(!fixture.has("import-submit", cx));
    // Nothing of it is open any more.
    assert!(fixture.close(cx));
    fixture.press("escape", cx);
    assert!(!fixture.has_dialog(cx));
}

#[gpui_kit::test]
async fn an_import_that_cannot_be_saved_is_taken_back(cx: &mut TestAppContext) {
    let (fixture, jobs) = sent(cx).await;
    assert_eq!(fixture.tree(cx).find("web-01").len(), 1);
    jobs.next().unwrap().send(Err(too_large())).unwrap();
    cx.run_until_parked();
    assert!(fixture.tree(cx) == Tree::default());
    let problem = strings::import_not_saved(&too_large());
    fixture.shows(
        &[&problem, TOO_LARGE, "Will be added: 1 folder, 2 servers"],
        cx,
    );
    assert!(!fixture.close(cx), "the window is still in use");
    // The file on the disk can be the new one, so the old tree goes there again.
    jobs.next().unwrap().send(Ok(())).unwrap();
    cx.run_until_parked();
    assert!(jobs.next().is_none());

    // The same list is still good.
    fixture.choose("import-submit", cx);
    jobs.next().unwrap().send(Ok(())).unwrap();
    cx.run_until_parked();
    fixture.shows(&["Added: 1 folder, 2 servers"], cx);
    fixture.does_not_show(&[&problem], cx);
    assert_eq!(fixture.tree(cx).find("web-01").len(), 1);
}

/// The tab saves its password after a login. Both saves have the tree that is too large.
#[gpui_kit::test]
async fn a_password_of_somebody_else_does_not_keep_the_import(cx: &mut TestAppContext) {
    let (fixture, jobs) = with_jobs(cx).await;
    let own = fixture.server(None, "own", cx);
    jobs.next().unwrap().send(Ok(())).unwrap();
    send(&fixture, cx);
    fixture.save_password(own, "s3cret", cx);
    refuse_all(&jobs, 2, cx);
    let tree = fixture.tree(cx);
    assert!(tree.find("web-01").is_empty() && tree.get(own).is_some());
    let saved = fixture.saved_secret(own, SecretKind::Password, cx);
    assert_eq!(saved.as_deref(), Some("s3cret"));
    fixture.shows(&[&strings::import_not_saved(&too_large())], cx);
    jobs.next().unwrap().send(Ok(())).unwrap();
    cx.run_until_parked();
    assert!(jobs.next().is_none() && !fixture.has("save-again", cx));
}

/// Taking it back would take the other change, too.
#[gpui_kit::test]
async fn an_import_stays_if_the_tree_has_changed_since(cx: &mut TestAppContext) {
    let (fixture, jobs) = sent(cx).await;
    fixture.add_server("later", cx);
    refuse_all(&jobs, 2, cx);
    let tree = fixture.tree(cx);
    assert_eq!(
        (tree.find("web-01").len(), tree.find("later").len()),
        (1, 1)
    );
    let problem = strings::import_only_in_memory(&too_large());
    fixture.shows(&[&problem], cx);
    let workspace = fixture.workspace(cx).unwrap();
    let again = |cx: &mut TestAppContext| {
        workspace.update(cx, |workspace, cx| workspace.save(cx));
        fixture.shows(&["Added: 1 folder, 2 servers"], cx);
        jobs.next().unwrap()
    };
    // The reason of now is the one that counts.
    let other = NotSaved::Failed("the disk is full".to_owned());
    again(cx).send(Err(other.clone())).unwrap();
    cx.run_until_parked();
    fixture.shows(&[&strings::import_only_in_memory(&other)], cx);
    fixture.does_not_show(&[&problem], cx);
    again(cx).send(Ok(())).unwrap();
    cx.run_until_parked();
    fixture.shows(&["Added: 1 folder, 2 servers"], cx);
    fixture.does_not_show(&["Imported, but not saved yet"], cx);
}

/// A tab, the selection and the properties can be about a server that goes.
#[gpui_kit::test]
async fn nothing_breaks_without_the_nodes_of_an_import(cx: &mut TestAppContext) {
    let (fixture, jobs) = sent(cx).await;
    let web = fixture.tree(cx).find("web-01")[0];
    let _line = fixture.open_server(web, cx);
    fixture.update(cx, |main, window, cx| {
        let properties = main.stage.properties().unwrap().clone();
        properties.update(cx, |properties, cx| {
            properties.show(Some(web), window, cx);
        });
    });
    assert!(fixture.has("prop-host", cx));
    refuse_all(&jobs, 1, cx);
    assert!(fixture.tree(cx).get(web).is_none());
    assert!(!fixture.has("prop-host", cx));
    fixture.shows(&[strings::NOT_SELECTED], cx);
    jobs.next().unwrap().send(Ok(())).unwrap();
    cx.run_until_parked();
    fixture.choose("import-close", cx);
    fixture.event(0, SessionEvent::Closed { exit_status: None }, cx);
    fixture.click_tab(0, cx);
    fixture.press_enter_later(cx);
    assert_eq!(fixture.reasons(cx), [strings::SERVER_IS_GONE]);
    assert!(fixture.close(cx));
}

/// The first answer after the end is the one that counts.
#[gpui_kit::test]
async fn closing_waits_for_the_save_of_an_import(cx: &mut TestAppContext) {
    let (fixture, jobs) = sent(cx).await;
    assert!(!fixture.close(cx));
    assert_eq!(fixture.notices(cx), 0, "there is nothing to answer");
    jobs.next().unwrap().send(Ok(())).unwrap();
    assert!(fixture.is_gone(cx));

    let (fixture, jobs) = sent(cx).await;
    assert!(!fixture.close(cx));
    jobs.next().unwrap().send(Err(too_large())).unwrap();
    cx.run_until_parked();
    if let Some(job) = jobs.next() {
        job.send(Ok(())).unwrap();
    }
    assert!(!fixture.is_gone(cx), "nobody would know that it has failed");
    fixture.shows(&[TOO_LARGE], cx);
    assert_eq!(fixture.notices(cx), 0, "there is nothing to answer");
}
