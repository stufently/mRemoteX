//! A tab without tmux: nobody sees there that the agent is gone.

use mrx_agent::{Source, Status};
use mrx_core::Agent;

use super::{ASKS, MAYBE_WORKING, Stand, confirmed, report};

const MINUTE: u64 = 60;

fn tab(status: Status) -> Stand {
    let mut stand = Stand::new(Agent::Claude);
    stand.poll(0, report(Source::Tab, status));
    stand
}

#[test]
fn a_question_is_unknown_ten_seconds_after_input() {
    let mut stand = tab(ASKS);
    assert_eq!(stand.look(1000), confirmed(ASKS));
    assert_eq!(stand.waiting(), Some(0));
    assert_eq!(stand.pane.next_change(), None);
    stand.typed(1000);
    // More input does not make it longer.
    stand.typed(1009);
    stand.changes(1010, Some((ASKS, true)), confirmed(Status::Unknown));
    // Somebody has answered: no reason for a notification.
    assert_eq!(stand.waiting(), None);
}

#[test]
fn a_report_after_input_counts() {
    for status in [Status::Working, ASKS, Status::Done] {
        let mut stand = tab(ASKS);
        stand.typed(5);
        stand.poll(14, report(Source::Tab, status));
        assert_eq!(stand.look(15), confirmed(status));
        assert_eq!(stand.look(100), confirmed(status));
    }
}

#[test]
fn work_is_a_guess_after_half_an_hour_of_silence() {
    let mut stand = tab(Status::Working);
    let working = confirmed(Status::Working);
    assert_eq!(stand.look(29 * MINUTE), working);
    stand.changes(30 * MINUTE, working, MAYBE_WORKING);
    // The same report again is a sign of life.
    stand.poll(29 * MINUTE, report(Source::Tab, Status::Working));
    stand.changes(59 * MINUTE, working, MAYBE_WORKING);
}

/// With tmux the process is looked at, so silence means work.
#[test]
fn only_a_tab_doubts_long_work() {
    let mut stand = Stand::working(Agent::Claude);
    assert_eq!(stand.look(31 * MINUTE), confirmed(Status::Working));
    stand.poll(3, report(Source::Tmux, Status::Working));
    assert_eq!(stand.look(31 * MINUTE), confirmed(Status::Working));
    assert_eq!(stand.pane.next_change(), None);
}

#[test]
fn there_are_no_pauses() {
    for status in [Status::Done, Status::Error] {
        let mut stand = Stand::new(Agent::Codex);
        stand.poll(0, report(Source::Tab, Status::Working));
        stand.poll(1, report(Source::Tab, status));
        assert_eq!(stand.look(1), confirmed(status));
        assert_eq!(stand.pane.next_change(), None);
    }
}
