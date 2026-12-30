//! The clock of the server can be wrong and can jump.

use mrx_agent::{Stamp, Status};
use mrx_core::Agent;

use super::{ASKS, SERVER, Stand, confirmed, hook, hook_at};

const DAY: u64 = 24 * 60 * 60;

const DONE: Status = Status::Done;
const WORKING: Status = Status::Working;

/// Another time on the server than here is no difference.
#[test]
fn a_clock_that_is_wrong_changes_nothing() {
    for server in [SERVER - DAY, SERVER + DAY] {
        let mut stand = Stand::new(Agent::Claude);
        for (at, status, event) in [(0, WORKING, 0), (3, DONE, 2)] {
            let raw = hook_at(status, server + event);
            stand.pane.update(Some(raw), server + at, stand.at(at));
        }
        stand.changes(7, confirmed(WORKING), confirmed(DONE));
    }
}

#[test]
fn a_jump_during_the_pause_changes_nothing() {
    for server in [SERVER - DAY, SERVER + DAY] {
        let mut stand = Stand::working(Agent::Claude);
        stand.poll(3, hook(DONE, 3));
        stand
            .pane
            .update(Some(hook(DONE, 3)), server + 6, stand.at(6));
        stand.changes(8, confirmed(WORKING), confirmed(DONE));
        stand
            .pane
            .update(Some(hook(DONE, 3)), server + 9, stand.at(9));
        assert_eq!(stand.look(9), confirmed(DONE));
        stand.pane.looked_at();
        stand
            .pane
            .update(Some(hook(DONE, 3)), server + 12, stand.at(12));
        assert_eq!(stand.look(12), confirmed(Status::Idle));
    }
}

/// Between the event and the poll: the event is not older than the poll before it.
#[test]
fn a_jump_before_the_poll_does_not_end_the_pause() {
    for (server, end) in [(SERVER - DAY, 8), (SERVER + DAY, 5)] {
        let mut stand = Stand::working(Agent::Claude);
        stand
            .pane
            .update(Some(hook(DONE, 2)), server + 3, stand.at(3));
        stand.changes(end, confirmed(WORKING), confirmed(DONE));
    }
}

/// Nobody knows when the question has come, so the input before the poll is no answer.
#[test]
fn a_jump_does_not_hide_a_question() {
    for server in [SERVER - DAY, SERVER + DAY] {
        let mut stand = Stand::working(Agent::Claude);
        stand.typed(1);
        stand
            .pane
            .update(Some(hook(ASKS, 2)), server + 3, stand.at(3));
        assert_eq!(stand.look(3), confirmed(ASKS));
    }
}

#[test]
fn absurd_times_are_no_panic() {
    for (stamp, server) in [
        ("0000000000000000000", u64::MAX),
        ("9999999999999999999", 0),
    ] {
        let mut stand = Stand::new(Agent::Claude);
        let mut raw = hook(DONE, 0);
        raw.stamp = Stamp::new(stamp);
        stand.pane.update(Some(raw), server, stand.at(100));
        // The clock of this computer does not go back, but an event can come late.
        stand.typed(0);
        assert_eq!(stand.look(200), confirmed(DONE));
        assert!(stand.look(0).is_some());
        stand.pane.update(None, 0, stand.at(0));
    }
}
