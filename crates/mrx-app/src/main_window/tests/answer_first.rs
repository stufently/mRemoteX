//! X while a question is open: the window stays, and the user learns why.

use super::super::closing::CLOSE_LIMIT;
use super::*;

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
