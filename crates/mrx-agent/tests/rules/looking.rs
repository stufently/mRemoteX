//! A finished turn that a person has seen.

use mrx_agent::{Source, Status};
use mrx_core::Agent;

use super::{ASKS, Stand, confirmed, hook, report};

const DONE: Status = Status::Done;
const IDLE: Status = Status::Idle;

#[test]
fn a_seen_end_does_not_come_back() {
    let mut stand = Stand::working(Agent::Claude);
    stand.poll(3, hook(DONE, 3));
    stand.poll(9, hook(DONE, 3));
    assert_eq!(stand.look(9), confirmed(DONE));
    assert_eq!(stand.pane.looked_at(), hook(DONE, 3).stamp);
    assert_eq!(stand.look(9), confirmed(IDLE));
    // Nothing new to remember.
    assert_eq!(stand.pane.looked_at(), None);
    stand.poll(12, hook(DONE, 3));
    stand.pane.update(None, 0, stand.at(15));
    stand.poll(18, hook(DONE, 3));
    assert_eq!(stand.look(18), confirmed(IDLE));
    // The next end, although nobody has seen the work before it.
    stand.poll(21, hook(DONE, 20));
    stand.changes(25, confirmed(IDLE), confirmed(DONE));
}

/// The result is on the screen, only the pause is not over.
#[test]
fn an_end_can_be_seen_during_its_pause() {
    let mut stand = Stand::working(Agent::Claude);
    stand.poll(3, hook(DONE, 3));
    assert_eq!(stand.pane.looked_at(), hook(DONE, 3).stamp);
    stand.changes(8, confirmed(Status::Working), confirmed(IDLE));
}

/// The one before is still on the screen while the new one has its pause.
#[test]
fn looking_covers_the_former_end_too() {
    let mut stand = Stand::new(Agent::Claude);
    stand.poll(10, hook(DONE, 0));
    stand.poll(13, hook(DONE, 13));
    assert_eq!(stand.look(13), confirmed(DONE));
    assert_eq!(stand.pane.looked_at(), hook(DONE, 13).stamp);
    assert_eq!(stand.look(13), confirmed(IDLE));
    assert_eq!(stand.look(18), confirmed(IDLE));
}

#[test]
fn without_a_stamp_an_end_stays_seen_until_the_state_changes() {
    for source in [Source::Tmux, Source::Tab] {
        let mut stand = Stand::new(Agent::Claude);
        stand.poll(0, report(source, DONE));
        assert_eq!(stand.pane.looked_at(), None);
        stand.poll(3, report(source, DONE));
        assert_eq!(stand.look(3), confirmed(IDLE), "{source:?}");
        stand.poll(6, report(source, Status::Working));
        stand.poll(9, report(source, DONE));
        assert_eq!(stand.look(9), confirmed(DONE), "{source:?}");
    }
}

#[test]
fn looking_changes_nothing_but_an_end() {
    for status in [ASKS, Status::Error, Status::Working] {
        let mut stand = Stand::new(Agent::Claude);
        stand.poll(3, hook(status, 3));
        assert_eq!(stand.pane.looked_at(), None);
        assert_eq!(stand.look(3), confirmed(status));
    }
}
