//! Input of a person for an agent that waits, and since when it waits.

use mrx_agent::{Raw, Reason, Source, Status};
use mrx_core::Agent;

use super::{ASKS, MAYBE_WORKING, Stand, confirmed, hook, maybe, report};

#[test]
fn after_input_a_question_of_a_hook_is_only_a_guess_until_the_next_event() {
    let mut stand = Stand::working(Agent::Claude);
    stand.poll(3, hook(ASKS, 2));
    stand.typed(4);
    assert_eq!(stand.look(4), MAYBE_WORKING);
    // The same event again, also after an answer that could not be read.
    stand.poll(6, hook(ASKS, 2));
    assert_eq!(stand.look(6), MAYBE_WORKING);
    stand.pane.update(None, 0, stand.at(9));
    stand.poll(12, hook(ASKS, 2));
    assert_eq!(stand.look(12), MAYBE_WORKING);
    assert_eq!(stand.waiting(), None);
    // A new one: the arrow was no answer.
    stand.poll(15, hook(ASKS, 14));
    assert_eq!(stand.look(15), confirmed(ASKS));
    assert_eq!(stand.waiting(), Some(15));
}

#[test]
fn input_changes_nothing_but_a_question() {
    for status in [Status::Working, Status::Error, Status::Idle] {
        let mut stand = Stand::new(Agent::Claude);
        stand.poll(3, hook(status, 3));
        stand.typed(4);
        assert_eq!(stand.look(4), confirmed(status));
    }
}

/// tmux 3.9 has the next state of the agent with the next poll.
#[test]
fn input_does_not_change_what_tmux_says() {
    let mut stand = Stand::new(Agent::Claude);
    stand.poll(3, report(Source::Tmux, ASKS));
    stand.typed(4);
    assert_eq!(stand.look(100), confirmed(ASKS));
    assert_eq!(stand.waiting(), Some(3));
}

#[test]
fn input_also_answers_a_question_that_only_may_be_one() {
    let mut stand = Stand::working(Agent::Codex);
    stand.poll(3, maybe(hook(ASKS, 3)));
    stand.typed(5);
    assert_eq!(stand.look(5), confirmed(Status::Working));
    assert_eq!(stand.look(13), MAYBE_WORKING);
}

/// The answer can come before the poll that brings the question.
#[test]
fn only_input_after_the_question_answers_it() {
    // The question is from second 4, the poll from second 8.
    for (typed, shown) in [
        (3, confirmed(ASKS)),
        (4, confirmed(ASKS)),
        (5, MAYBE_WORKING),
        (7, MAYBE_WORKING),
    ] {
        let mut stand = Stand::working(Agent::Claude);
        stand.typed(typed);
        stand.poll(8, hook(ASKS, 4));
        assert_eq!(stand.look(8), shown, "{typed}");
        assert_eq!(stand.waiting().is_some(), shown == confirmed(ASKS));
    }
}

#[test]
fn a_wait_lasts_as_long_as_nothing_else_comes() {
    let question = Status::NeedsInput(Some(Reason::Question));
    let mut stand = Stand::working(Agent::Claude);
    assert_eq!(stand.waiting(), None);
    for (at, status) in [(3, ASKS), (6, ASKS), (9, ASKS), (12, question)] {
        // The same stamp twice, then new ones.
        stand.poll(at, hook(status, at / 6 * 6));
        assert_eq!(stand.waiting(), Some(3), "{at}");
    }
    stand.poll(15, hook(Status::Working, 14));
    assert_eq!(stand.waiting(), None);
    stand.poll(18, hook(ASKS, 17));
    assert_eq!(stand.waiting(), Some(18));
}

/// The former status is on the screen for the pause, but as a guess: nobody is waited for any more.
#[test]
fn a_wait_ends_with_the_report_and_not_with_its_pause() {
    for raw in [hook(Status::Done, 6), maybe(hook(ASKS, 6))] {
        let mut stand = Stand::working(Agent::Codex);
        stand.poll(3, hook(ASKS, 3));
        stand.poll(6, raw.clone());
        assert_eq!(stand.look(6), Some((ASKS, true)), "{raw:?}");
        assert_eq!(stand.waiting(), None, "{raw:?}");
        stand.typed(7);
        assert_eq!(stand.look(7), MAYBE_WORKING, "{raw:?}");
    }
}

#[test]
fn a_guess_is_no_wait() {
    let mut stand = Stand::working(Agent::Codex);
    stand.poll(3, maybe(hook(ASKS, 3)));
    stand.poll(20, maybe(hook(ASKS, 3)));
    assert_eq!(stand.look(20), Some((ASKS, true)));
    assert_eq!(stand.waiting(), None);
}

/// It belongs to the report on the screen and is not longer than the limit.
#[test]
fn the_message_comes_with_its_status() {
    let with = |raw: Raw, text: String| Raw {
        message: Some(text),
        ..raw
    };
    let mut stand = Stand::new(Agent::Claude);
    stand.poll(0, with(report(Source::Tmux, ASKS), "я".repeat(301)));
    let message = stand.pane.shown(stand.at(0)).unwrap().message;
    assert_eq!(message, Some("я".repeat(300)));
    // The same state with another text.
    stand.poll(3, with(report(Source::Tmux, ASKS), "ls".to_owned()));
    let message = stand.pane.shown(stand.at(3)).unwrap().message;
    assert_eq!(message.as_deref(), Some("ls"));
    assert_eq!(stand.waiting(), Some(0));

    let mut stand = Stand::new(Agent::Claude);
    stand.poll(0, with(report(Source::Tab, ASKS), "ls".to_owned()));
    stand.typed(1);
    assert!(stand.pane.shown(stand.at(10)).unwrap().message.is_some());
    assert_eq!(stand.pane.shown(stand.at(11)).unwrap().message, None);
}
