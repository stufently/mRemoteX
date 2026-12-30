//! What the agents in tabs without tmux say about themselves.

use mrx_agent::{Reason, Status};
use mrx_core::Agent;

use super::shell_fixture::shell;
use super::tmux::choosing::{asked, two};
use super::*;
use crate::terminal_view::REPORT_PAUSE;

pub const ASKS: &str = "\x1b]7501;state=blocked:kind=question:app=claude-code\x07";
const WORKS: &str = "\x1b]7501;state=working:app=claude-code\x07";
const PROMPT: &str = "\x1b]133;A\x07";
const QUESTION: Status = Status::NeedsInput(Some(Reason::Question));

impl Fixture {
    /// The session of this tab writes. Gives what the terminal answers.
    pub fn writes(&self, index: usize, output: &str, cx: &mut TestAppContext) -> Vec<u8> {
        let reply = self.update(cx, |main, _, _| {
            let tab = main.tabs.iter().nth(index).unwrap();
            tab.terminal().feed(output.as_bytes())
        });
        cx.run_until_parked();
        reply
    }

    fn agent(&self, index: usize, cx: &TestAppContext) -> Option<(Agent, Status)> {
        self.main.read_with(cx, |main, _| {
            let agent = main.tabs.iter().nth(index).unwrap().agent();
            agent.map(|(agent, raw)| (*agent, raw.status))
        })
    }
}

/// Nothing draws a tab in the background, and its agent is the one that somebody waits for.
#[gpui_kit::test]
async fn an_agent_in_a_hidden_tab_is_heard(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    for index in 0..2 {
        fixture.open_server(id, cx);
        fixture.event(index, SessionEvent::Connected, cx);
    }
    assert_eq!(fixture.active(cx), Some(1));
    assert!(!fixture.writes(0, "\x1b]7501;?\x07", cx).is_empty());
    fixture.writes(0, ASKS, cx);
    assert_eq!(fixture.agent(0, cx), Some((Agent::Claude, QUESTION)));
    assert_eq!(fixture.agent(1, cx), None);
    // The window does not run after each report, but it misses none that stays.
    fixture.writes(0, PROMPT, cx);
    fixture.writes(0, WORKS, cx);
    assert_eq!(fixture.agent(0, cx), Some((Agent::Claude, QUESTION)));
    cx.executor().advance_clock(REPORT_PAUSE);
    cx.run_until_parked();
    assert_eq!(fixture.agent(0, cx), Some((Agent::Claude, Status::Working)));
    // The connection ends, and nobody knows what becomes of the agent.
    fixture.event(0, SessionEvent::Closed { exit_status: None }, cx);
    assert_eq!(fixture.agent(0, cx), None);
    cx.executor().advance_clock(REPORT_PAUSE);
    cx.run_until_parked();
    assert_eq!(fixture.agent(0, cx), None);
}

/// tmux would pass on the state of its active pane, and the poll knows all of them.
#[gpui_kit::test]
async fn a_tab_that_becomes_one_of_tmux_hears_no_agent(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = asked(cx).await;
    crate::double_click::let_time_pass();
    fixture.pick("billing", cx);
    wire.find(&two(), cx);
    fixture.event(0, SessionEvent::Connected, cx);
    assert!(fixture.writes(0, "\x1b]7501;?\x07", cx).is_empty());
    fixture.writes(0, ASKS, cx);
    assert_eq!(fixture.agent(0, cx), None);
}

#[gpui_kit::test]
async fn a_local_shell_hears_no_agent(cx: &mut TestAppContext) {
    let fixture = Fixture::with_shell(shell("cmd", "Command Prompt"), cx).await;
    assert!(fixture.writes(0, "\x1b]7501;?\x07", cx).is_empty());
    fixture.writes(0, ASKS, cx);
    assert_eq!(fixture.agent(0, cx), None);
}
