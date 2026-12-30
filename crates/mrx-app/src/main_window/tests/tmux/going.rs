//! A row of an agent leads to its pane.

use super::ending::said;
use super::listed::{PAUSE, listed};
use super::*;

pub const OURS: u32 = 4711;
pub const CODEX: &str = "Codex: needs your answer (question), window @301, pane %301";
const PANE_GONE: &str = "The pane of the agent is not there any more.";

/// Two agents, and our client shows the first one.
pub fn two() -> Tmux {
    let tmux = Tmux {
        windows: 2,
        clients: vec![(OURS, 3)],
        ..Tmux::new(&[(3, "billing")])
    };
    tmux.hook(300, "claude", "blocked:permission", 60)
        .hook(301, "codex", "blocked:question", 20)
}

/// The same without a window of ours.
pub fn alone() -> Tmux {
    Tmux {
        clients: Vec::new(),
        ..two()
    }
}

/// The first tab has the shell, and the second one shows the session. The connections are in this
/// order, too, and the first one runs the commands.
pub async fn on_screen(
    tmux: &Tmux,
    cx: &mut TestAppContext,
) -> (Fixture, NodeId, TcpListener, [Wire; 2]) {
    let (fixture, id, server, wire) = listed(tmux, cx).await;
    let row = fixture.rows(cx)[1].clone();
    let (_, client) = fixture.client(&row, OURS, tmux, cx);
    fixture.wait(PAUSE, cx);
    wire.find(tmux, cx);
    (fixture, id, server, [wire, client])
}

impl Fixture {
    pub fn show_tab(&self, index: usize, cx: &mut TestAppContext) {
        self.update(cx, |main, window, cx| main.select_tab(index, window, cx));
    }

    pub fn is_told(&self, text: &str, cx: &mut TestAppContext) -> bool {
        self.accessibility_tree(cx)
            .replace("\\\"", "\"")
            .contains(text)
    }
}

impl Wire {
    /// The pane that the only command brings to the front. None: it is a poll.
    pub fn wanted_pane(&self) -> Option<u32> {
        let polls = self.polls.borrow();
        assert_eq!(polls.len(), 1, "one at a time");
        pane_in(&polls[0].script)
    }

    pub fn pane_is_shown(&self, cx: &mut TestAppContext) {
        self.say(&said("~SESSION\n~PANE\n~R0\n", ""), cx);
    }

    /// The same of the command that shows the session.
    pub fn pane_of_client(&self) -> Option<u32> {
        let programs = self.programs.borrow();
        assert_eq!(programs.len(), 1);
        pane_in(&programs[0])
    }
}

fn pane_in(command: &str) -> Option<u32> {
    let (before, pane) = command.split_once("select-pane -t $3:@")?;
    assert!(before.contains("{session_created},1798300100}"));
    assert!(command.contains("select-window -t $3:@"));
    let pane = pane.split_once(".%")?.1;
    let end = pane.find(|c: char| !c.is_ascii_digit())?;
    pane[..end].parse().ok()
}

#[gpui_kit::test]
async fn an_open_session_brings_the_pane_to_the_front(cx: &mut TestAppContext) {
    let (fixture, _, _server, [wire, client]) = on_screen(&two(), cx).await;
    for key in ["double click", "enter", strings::OPEN] {
        fixture.show_tab(0, cx);
        match key {
            "enter" => {
                fixture.select(CODEX, cx);
                fixture.press("enter", cx);
            }
            strings::OPEN => fixture.choose_in_menu(CODEX, key, cx),
            _ => fixture.double_click_row(CODEX, cx),
        }
        assert_eq!((fixture.tabs(cx), fixture.active(cx)), (2, Some(1)));
        assert_eq!(wire.wanted_pane(), Some(301), "{key}");
        // The next poll waits for it.
        fixture.wait(PAUSE * 2, cx);
        assert_eq!(wire.polls(), 1);
        wire.pane_is_shown(cx);
        fixture.wait(PAUSE, cx);
        assert_eq!(wire.wanted_pane(), None);
        // And it waits for a poll.
        wire.find(&two(), cx);
    }
    fixture.wait(PAUSE, cx);
    fixture.double_click_row(CODEX, cx);
    assert_eq!(wire.wanted_pane(), None);
    wire.find(&two(), cx);
    assert_eq!(wire.wanted_pane(), Some(301));
    wire.pane_is_shown(cx);

    // The session itself switches nothing.
    let row = fixture.rows(cx)[1].clone();
    fixture.double_click_row(&row, cx);
    assert_eq!((wire.polls(), client.polls()), (0, 0));
    assert_eq!(client.pane_of_client(), None);
    assert_eq!(fixture.notices(cx), 0);
}

#[gpui_kit::test]
async fn a_pane_that_cannot_be_shown_is_told(cx: &mut TestAppContext) {
    let failed = "The pane of the agent was not shown";
    type Say = Box<dyn Fn(&str) -> Answer>;
    let cases: [(Say, &str); 6] = [
        (Box::new(said("~SESSION\n~R0\n", "")), PANE_GONE),
        (
            Box::new(said("~R0\n", "")),
            "The session \"billing\" has ended.",
        ),
        (Box::new(said("~R1\n", "server refused\n")), failed),
        (Box::new(|_| Err(ExecError::Timeout)), failed),
        (Box::new(|_| Err(ExecError::Lost)), failed),
        (Box::new(|_| Err(ExecError::NoChannel)), failed),
    ];
    for (say, text) in cases {
        let (fixture, _, _server, [wire, _]) = on_screen(&two(), cx).await;
        fixture.double_click_row(CODEX, cx);
        assert_eq!(wire.wanted_pane(), Some(301), "{text}");
        assert!(!fixture.is_told(text, cx));
        wire.say(&say, cx);
        assert!(fixture.is_told(text, cx), "{text}");
        assert_eq!((fixture.tabs(cx), fixture.active(cx)), (2, Some(1)));
        assert_eq!(fixture.state(1, cx), "connected");
    }
}

#[gpui_kit::test]
async fn a_new_client_begins_with_the_pane(cx: &mut TestAppContext) {
    let moved = Tmux {
        moved: Some((301, 309)),
        ..alone()
    };
    let one = Tmux {
        windows: 1,
        ..alone()
    };
    for (now, pane) in [(alone(), Some(301)), (moved, Some(301)), (one, None)] {
        let (fixture, _, _server, wire) = listed(&alone(), cx).await;
        let (_, client) = fixture.client(CODEX, OURS, &now, cx);
        assert_eq!(client.pane_of_client(), pane);
        if now.moved.is_some() {
            assert!(client.programs.borrow()[0].contains("select-window -t $3:@309"));
        }
        assert_eq!(fixture.is_told(PANE_GONE, cx), pane.is_none());
        assert_eq!(fixture.state(1, cx), "connected");
        assert_eq!((wire.polls(), client.polls()), (0, 0));
    }
}
