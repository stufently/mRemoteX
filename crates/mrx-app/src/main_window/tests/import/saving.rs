//! An import and the disk: one save for all of it, or nothing has happened.

use super::*;
use crate::saver::NotSaved;
use crate::saver::tests::Jobs;

const TOO_LARGE: &str = "connections.json would be too large";

fn too_large() -> NotSaved {
    NotSaved::Failed(TOO_LARGE.to_owned())
}

/// The import is in the tree and waits for the disk.
async fn sent(cx: &mut TestAppContext) -> (Fixture, Jobs) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, news) = Fixture::with_jobs(dir, cx).await;
    // It would end the wait for news.
    std::mem::forget(news);
    fixture.import(STANDARD, cx);
    fixture.choose("import-submit", cx);
    (fixture, jobs)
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

/// Taking it back would take the other change, too.
#[gpui_kit::test]
async fn an_import_stays_if_the_tree_has_changed_since(cx: &mut TestAppContext) {
    let (fixture, jobs) = sent(cx).await;
    fixture.add_server("later", cx);
    while let Some(job) = jobs.next() {
        job.send(Err(too_large())).unwrap();
        cx.run_until_parked();
    }
    let tree = fixture.tree(cx);
    assert_eq!(
        (tree.find("web-01").len(), tree.find("later").len()),
        (1, 1)
    );
    fixture.shows(&[&strings::import_only_in_memory(&too_large())], cx);
    assert!(fixture.has("save-again", cx));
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
}
