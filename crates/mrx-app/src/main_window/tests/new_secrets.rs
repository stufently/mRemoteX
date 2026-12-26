//! "Start new saved passwords" fails while changes are not saved either.

use mrx_store::Warning;

use super::*;
use crate::saver::{News, NotSaved};

#[gpui_kit::test]
async fn new_passwords_can_be_tried_again_next_to_unsaved_changes(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, news) = Fixture::with_jobs(dir, cx).await;
    let failed = || Err(NotSaved::Failed("the disk is full".into()));
    news.send(News::Warnings(vec![Warning::SecretsUnreadable]))
        .unwrap();
    fixture.add_server("a", cx);
    jobs.next().unwrap().send(failed()).unwrap();
    fixture.click("new-secrets", cx);
    jobs.next().unwrap().send(failed()).unwrap();
    let texts = fixture.texts(cx);
    assert!(texts.contains("Changes are not saved: "), "{texts}");
    assert!(texts.contains("still in place"), "{texts}");

    // The button is still there. After it works, the changes are saved too.
    fixture.click("new-secrets", cx);
    jobs.next().unwrap().send(Ok(())).unwrap();
    assert!(!fixture.texts(cx).contains("still in place"));
    jobs.next().unwrap().send(Ok(())).unwrap();
    let workspace = fixture.workspace(cx).unwrap();
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |workspace, _| workspace.is_saved()));
}
