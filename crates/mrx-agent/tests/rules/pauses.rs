//! Reports of hooks that count only after a pause.

use mrx_agent::{Raw, Source, Status};
use mrx_core::Agent;

use super::{ASKS, MAYBE_WORKING, Stand, confirmed, hook, maybe, report};

const AGENTS: [Agent; 5] = [
    Agent::Claude,
    Agent::Codex,
    Agent::Antigravity,
    Agent::Qwen,
    Agent::OpenCode,
];

/// How long the former status stays, for each agent.
fn pauses(agent: Agent) -> [(Raw, u64); 7] {
    let error = if agent == Agent::Codex { 10 } else { 0 };
    [
        (hook(Status::Done, 100), 5),
        (hook(Status::Error, 100), error),
        (maybe(hook(ASKS, 100)), 10),
        (hook(ASKS, 100), 0),
        (hook(Status::Working, 100), 0),
        (hook(Status::Idle, 100), 0),
        // An agent says it itself, and only when it is so.
        (report(Source::Tmux, Status::Done), 0),
    ]
}

#[test]
fn the_former_status_stays_for_the_pause() {
    for agent in AGENTS {
        for (raw, pause) in pauses(agent) {
            // Known before: it stays. Not known: only a guess.
            for (known, before) in [(true, confirmed(Status::Idle)), (false, MAYBE_WORKING)] {
                let mut stand = Stand::new(agent);
                if known {
                    stand.poll(97, hook(Status::Idle, 90));
                }
                let after = Some((raw.status, raw.maybe));
                stand.poll(100, raw.clone());
                if pause == 0 {
                    assert_eq!(stand.look(100), after, "{agent:?} {raw:?}");
                    assert_eq!(stand.pane.next_change(), None);
                } else {
                    stand.changes(100 + pause, before, after);
                }
            }
        }
    }
}

/// The age is by the clock of the server, not since the poll that has brought the event.
#[test]
fn the_pause_begins_with_the_event() {
    for (age, shown) in [(4, MAYBE_WORKING), (5, confirmed(Status::Done))] {
        let mut stand = Stand::new(Agent::Claude);
        stand.poll(100, hook(Status::Done, 100 - age));
        assert_eq!(stand.look(100), shown, "{age}");
    }
    for (age, shown) in [(9, MAYBE_WORKING), (10, confirmed(Status::Error))] {
        let mut stand = Stand::new(Agent::Codex);
        stand.poll(100, hook(Status::Error, 100 - age));
        assert_eq!(stand.look(100), shown, "{age}");
    }
}

#[test]
fn an_agent_that_goes_on_was_never_done() {
    let mut stand = Stand::working(Agent::Claude);
    stand.poll(3, hook(Status::Done, 1));
    for at in 3..6 {
        assert_eq!(stand.look(at), confirmed(Status::Working), "{at}");
    }
    stand.poll(6, hook(Status::Working, 4));
    for at in [6, 7, 100] {
        assert_eq!(stand.look(at), confirmed(Status::Working), "{at}");
    }
    assert_eq!(stand.pane.next_change(), None);
}

/// What was on the screen stays, not the report that nobody has seen.
#[test]
fn a_pause_after_a_pause_keeps_what_was_shown() {
    let mut stand = Stand::working(Agent::Codex);
    stand.poll(3, hook(Status::Done, 3));
    stand.poll(6, hook(Status::Error, 6));
    stand.changes(16, confirmed(Status::Working), confirmed(Status::Error));
}

/// The clock of the server without nanoseconds gives both the same stamp.
#[test]
fn another_state_with_the_same_stamp_is_another_event() {
    let mut stand = Stand::working(Agent::Claude);
    stand.poll(3, hook(ASKS, 0));
    assert_eq!(stand.look(3), confirmed(ASKS));
}

#[test]
fn without_a_report_the_state_is_unknown() {
    let mut stand = Stand::new(Agent::Claude);
    assert!(stand.pane.shown(stand.start).is_none());
    for raw in [hook(ASKS, 0), hook(Status::Done, 0)] {
        stand.poll(0, raw);
        stand.pane.update(None, 0, stand.at(3));
        assert_eq!(stand.look(3), confirmed(Status::Unknown));
        assert_eq!(stand.look(100), confirmed(Status::Unknown));
        assert_eq!(stand.waiting(), None);
        assert_eq!(stand.pane.next_change(), None);
    }
    // And Unknown is nothing that could stay for the pause.
    stand.poll(103, hook(Status::Done, 103));
    stand.changes(108, MAYBE_WORKING, confirmed(Status::Done));
}
