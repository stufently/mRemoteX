//! Closing the window while something is not saved.

use super::super::closing::CLOSE_LIMIT;
use super::*;
use crate::saver::NotSaved;

fn disk_full() -> NotSaved {
    NotSaved::Failed("connections.json cannot be written: the disk is full".into())
}

#[gpui_kit::test]
async fn closing_waits_for_the_last_save(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, _news) = Fixture::with_jobs(dir, cx).await;
    fixture.add_server("a", cx);
    let slow = jobs.next().unwrap();
    // Twice: somebody is impatient.
    assert!(!fixture.close(cx) && !fixture.close(cx));
    assert!(jobs.next().is_none(), "one save is enough");
    let texts = fixture.texts(cx);
    assert!(texts.contains(strings::SAVING_BEFORE_CLOSE), "{texts}");
    cx.executor()
        .advance_clock(CLOSE_LIMIT - Duration::from_millis(1));
    assert!(!fixture.is_gone(cx) && !fixture.has("close-anyway", cx));
    slow.send(Ok(())).unwrap();
    assert!(fixture.is_gone(cx));
    assert!(!jobs.is_abandoned());
}

#[gpui_kit::test]
async fn after_the_limit_closing_asks(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, _news) = Fixture::with_jobs(dir, cx).await;
    fixture.add_server("a", cx);
    let slow = jobs.next().unwrap();
    assert!(!fixture.close(cx));
    cx.executor().advance_clock(CLOSE_LIMIT);
    cx.run_until_parked();
    assert!(fixture.has("close-anyway", cx));
    // The button that loses nothing has the keyboard.
    fixture.press("enter", cx);
    assert!(!fixture.is_gone(cx) && !fixture.has("close-anyway", cx));
    assert!(!jobs.is_abandoned());

    assert!(!fixture.close(cx));
    cx.executor().advance_clock(CLOSE_LIMIT);
    cx.run_until_parked();
    // The disk answers at last, and the user still wants to close.
    slow.send(Ok(())).unwrap();
    assert!(fixture.is_gone(cx));
}

#[gpui_kit::test]
async fn closing_after_a_failed_save_tries_once_more(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, _news) = Fixture::with_jobs(dir, cx).await;
    fixture.add_server("a", cx);
    jobs.next().unwrap().send(Err(disk_full())).unwrap();
    cx.run_until_parked();
    assert!(!fixture.close(cx));
    jobs.next().unwrap().send(Err(disk_full())).unwrap();
    cx.run_until_parked();
    // At once: there is nothing to wait for.
    assert!(fixture.has("close-anyway", cx));
    // The second click of a double click.
    fixture.click("close-anyway", cx);
    assert!(!fixture.is_gone(cx) && !jobs.is_abandoned());
    fixture.choose("close-anyway", cx);
    assert!(fixture.is_gone(cx) && jobs.is_abandoned());
}

#[gpui_kit::test]
async fn without_changes_the_window_closes_at_once(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, _news) = Fixture::with_jobs(dir, cx).await;
    assert!(fixture.close(cx));
    assert!(jobs.next().is_none());
}

/// The user goes on typing while the disk is slow.
#[gpui_kit::test]
async fn what_is_typed_while_closing_waits_is_saved_too(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, _news) = Fixture::with_jobs(dir, cx).await;
    fixture.add_server("a", cx);
    let slow = jobs.next().unwrap();
    fixture.select("a", cx);
    assert!(!fixture.close(cx));
    fixture.replace_text("prop-name", "b", cx);
    slow.send(Ok(())).unwrap();
    assert!(!fixture.is_gone(cx), "the name is lost");
    assert!(fixture.has_row("b", cx));
    // It still closes by itself.
    jobs.next().unwrap().send(Ok(())).unwrap();
    assert!(fixture.is_gone(cx));
}
