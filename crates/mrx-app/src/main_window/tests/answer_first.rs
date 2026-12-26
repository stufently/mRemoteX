//! X while a question is open: the window stays, and the user learns why.

use mrx_core::NodeId;

use super::super::closing::CLOSE_LIMIT;
use super::*;
use crate::saver::tests::Jobs;

impl Fixture {
    /// Clicks on X again and again. There is one message then.
    fn is_told_to_answer(&self, cx: &mut TestAppContext) {
        for _ in 0..3 {
            assert!(!self.close(cx));
            assert_eq!(self.notices(cx), 1);
        }
        let read = self.read_aloud(cx);
        assert!(read.contains(strings::ANSWER_FIRST), "{read}");
    }
}

#[gpui_kit::test]
async fn closing_under_a_question_says_what_to_do(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let id = fixture.server(None, "web-01", cx);
    fixture.save_password(id, "s3cret", cx);
    fixture.select("web-01", cx);
    fixture.replace_text("prop-host", "192.0.2.5", cx);
    // This one brings the question, which says enough.
    assert!(!fixture.close(cx));
    assert!(fixture.has("login-agree", cx));
    assert_eq!(fixture.notices(cx), 0);
    fixture.is_told_to_answer(cx);

    // It was one question.
    fixture.press("escape", cx);
    assert!(!fixture.has_dialog(cx));
    assert_eq!(fixture.value_of("prop-host", cx), "web-01.example");
}

#[gpui_kit::test]
async fn closing_under_its_own_question_says_the_same(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, _news) = Fixture::with_jobs(dir, cx).await;
    fixture.add_server("a", cx);
    let _slow = jobs.next().unwrap();
    assert!(!fixture.close(cx) && !fixture.close(cx));
    assert_eq!(fixture.notices(cx), 0, "the window says that it is saving");
    cx.executor().advance_clock(CLOSE_LIMIT);
    cx.run_until_parked();
    assert!(fixture.has("close-anyway", cx));
    fixture.is_told_to_answer(cx);
    fixture.choose("stay-open", cx);
    assert!(!fixture.has_dialog(cx) && !fixture.is_gone(cx));
}

/// A server outside of a folder that has a saved password. Everything is saved.
async fn with_a_folder(cx: &mut TestAppContext) -> (Fixture, Jobs, NodeId, NodeId) {
    let dir = tempfile::tempdir().unwrap();
    let (fixture, jobs, news) = Fixture::with_jobs(dir, cx).await;
    // It would end the wait for news.
    std::mem::forget(news);
    let prod = fixture.folder(None, "Prod", cx);
    let web = fixture.server(None, "web-01", cx);
    fixture.save_password(prod, "s3cret", cx);
    all_saved(&fixture, &jobs, cx);
    (fixture, jobs, prod, web)
}

fn all_saved(fixture: &Fixture, jobs: &Jobs, cx: &mut TestAppContext) {
    while let Some(job) = jobs.next() {
        job.send(Ok(())).unwrap();
        cx.run_until_parked();
    }
    let workspace = fixture.workspace(cx).unwrap();
    workspace.read_with(cx, |workspace, _| assert!(workspace.is_saved()));
}

/// No question holds the window after it has gone, however it went.
#[gpui_kit::test]
async fn closing_waits_for_the_question_of_a_move(cx: &mut TestAppContext) {
    for end in ["escape", "ask-cancel", "login-agree", "closed by code"] {
        let (fixture, jobs, prod, web) = with_a_folder(cx).await;
        fixture.take("web-01", cx);
        assert_eq!(fixture.marked_at("Prod", 0.5, cx), Some(prod));
        fixture.drop_at("Prod", 0.5, cx);
        assert!(fixture.has("login-agree", cx));
        fixture.is_told_to_answer(cx);
        match end {
            "escape" => fixture.press("escape", cx),
            "closed by code" => {
                fixture.window(cx, |window, cx| window.close_all_dialogs(cx));
                fixture.frame(cx);
            }
            button => fixture.choose(button, cx),
        }
        assert!(!fixture.has_dialog(cx), "{end}");
        let parent = fixture.document(cx, |all| all.tree.get(web).unwrap().parent);
        assert_eq!(parent, (end == "login-agree").then_some(prod), "{end}");
        all_saved(&fixture, &jobs, cx);
        assert!(fixture.close(cx), "{end}");
    }
}

#[gpui_kit::test]
async fn closing_waits_for_every_question_about_a_change(cx: &mut TestAppContext) {
    for by_code in [false, true] {
        let end = |fixture: &Fixture, cx: &mut TestAppContext| match by_code {
            true => fixture.window(cx, |window, cx| window.close_all_dialogs(cx)),
            false => fixture.press("escape", cx),
        };
        let (fixture, _jobs, ..) = with_a_folder(cx).await;
        fixture.choose_in_menu("web-01", strings::DELETE, cx);
        assert!(fixture.has("delete-agree", cx));
        fixture.is_told_to_answer(cx);
        end(&fixture, cx);
        assert!(fixture.close(cx), "delete, {by_code}");

        let (fixture, _jobs, ..) = with_a_folder(cx).await;
        fixture.make_tall(cx);
        fixture.select("Prod", cx);
        fixture.click("prop-password-ask", cx);
        assert!(fixture.has("remove-agree", cx));
        fixture.is_told_to_answer(cx);
        end(&fixture, cx);
        assert!(fixture.close(cx), "remove, {by_code}");
    }
}

/// Nothing that the user has begun is lost without its answer.
#[gpui_kit::test]
async fn closing_does_not_wait_for_a_question_about_a_copy(cx: &mut TestAppContext) {
    let (fixture, jobs, _, web) = with_a_folder(cx).await;
    fixture.save_password(web, "s3cret", cx);
    all_saved(&fixture, &jobs, cx);
    fixture.choose_in_menu("web-01", strings::COPY_PASSWORD, cx);
    assert!(fixture.has("copy-agree", cx));
    assert!(fixture.close(cx));
}
