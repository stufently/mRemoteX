//! An agent is done until somebody has seen it.

use std::time::{SystemTime, UNIX_EPOCH};

use gpui_kit::VisualTestContext;
use mrx_core::{Command, SeenEnd, SessionState};

use super::super::restoring::{folder_with, saved};
use super::listed::{PAUSE, listed};
use super::*;
use crate::agents::Mark;

/// Two panes, both done, and our client shows the second one.
fn done(shown: u32) -> Tmux {
    let tmux = Tmux {
        windows: 2,
        clients: vec![(4711, 3)],
        screens: vec![(4711, shown)],
        ..Tmux::new(&[(3, "billing")])
    };
    tmux.hook(300, "claude", "done:none", 20)
        .hook(301, "codex", "done:none", 20)
}

fn panes(session: &SessionState) -> Vec<u32> {
    session.seen.iter().map(|end| end.pane).collect()
}

impl Fixture {
    /// Of each agent in the only session.
    pub fn statuses(&self, cx: &mut TestAppContext) -> Vec<String> {
        let rows = self.rows(cx).into_iter();
        let agents = rows.filter(|row| row.contains(", pane %"));
        agents
            .map(|row| row.split(", window").next().unwrap().to_owned())
            .collect()
    }
}

#[gpui_kit::test]
async fn only_the_pane_on_the_screen_is_seen(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = listed(&done(300), cx).await;
    let both = ["Claude: done", "Codex: done"];
    assert_eq!(fixture.statuses(cx), both, "no tab shows the session");
    VisualTestContext::from_window(fixture.window, cx).deactivate_window();
    fixture.client("billing, agents: done, in use", 4711, &done(301), cx);
    fixture.wait(PAUSE, cx);
    wire.find(&done(301), cx);
    assert_eq!(fixture.statuses(cx), both, "the window is not in use");
    fixture.window(cx, |window, _| window.activate_window());
    cx.run_until_parked();
    let codex = ["Claude: done", "Codex: idle"];
    assert_eq!(fixture.statuses(cx), codex);

    fixture.update(cx, |main, window, cx| main.select_tab(0, window, cx));
    fixture.wait(PAUSE, cx);
    wire.find(&done(300), cx);
    assert_eq!(fixture.statuses(cx), codex, "another tab is on the screen");
    fixture.update(cx, |main, window, cx| main.select_tab(1, window, cx));
    assert_eq!(fixture.statuses(cx), ["Claude: idle", "Codex: idle"]);

    fixture.wait_until_saved(cx);
    let dir = fixture.quit(cx);
    assert_eq!(panes(&saved(dir.path())), [301, 300]);
}

#[gpui_kit::test]
async fn a_seen_end_does_not_come_back(cx: &mut TestAppContext) {
    let (_server, port) = silent_server();
    let mut id = None;
    let dir = folder_with(port, |[folder, server, _]| {
        id = Some(*server);
        let seen = |pane, stamp: &str| SeenEnd {
            server: *server,
            pid: 812,
            start: 1_798_300_000,
            pane,
            stamp: stamp.to_owned(),
        };
        SessionState {
            expanded: vec![*folder],
            // The second one was another end.
            seen: vec![
                seen(300, "1798300180000000000"),
                seen(301, "1798300170000000000"),
            ],
            ..SessionState::default()
        }
    });
    let fixture = Fixture::with_folder(dir, cx).await;
    let wire = fixture.shell(id.unwrap(), cx);
    wire.find(&done(300), cx);
    assert_eq!(fixture.statuses(cx), ["Claude: idle", "Codex: done"]);
    // When it was done stays under the pointer.
    let id = id.unwrap();
    let hint = fixture.agents(cx).read_with(cx, |agents, _| {
        let agents = agents.of_session(id, &crate::tmux::key(&billing(0)));
        Mark::of(&agents[0].sign).hint
    });
    let ended = Duration::from_secs(1_798_300_180);
    assert_eq!(hint, strings::agent_ended("Claude: idle", ended));

    fixture.run(Command::Remove { id }, cx);
    fixture.wait_until_saved(cx);
    let dir = fixture.quit(cx);
    assert!(
        panes(&saved(dir.path())).is_empty(),
        "the server is deleted"
    );
}

/// Such a report has no time of its own, so it is when this program has heard of the end.
#[gpui_kit::test]
async fn a_tab_without_tmux_says_when_the_agent_was_done(cx: &mut TestAppContext) {
    const DONE: &str = "\x1b]7501;state=done:app=claude-code\x07";
    const WORKS: &str = "\x1b]7501;state=working:app=claude-code\x07";
    let hint = |fixture: &Fixture, cx: &mut TestAppContext| {
        let tab = fixture
            .main
            .read_with(cx, |main, _| main.tabs.iter().next().unwrap().id);
        let agents = fixture.agents(cx);
        agents.read_with(cx, |agents, _| agents.of_tab(tab, None).unwrap().hint)
    };
    let now = || SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let (fixture, ..) = listed(&Tmux::new(&[]), cx).await;
    fixture.writes(0, WORKS, cx);
    assert_eq!(hint(&fixture, cx), "Claude: working");
    fixture.wait(PAUSE, cx);
    let before = now();
    fixture.writes(0, DONE, cx);
    let shown = hint(&fixture, cx);
    let possible = [before, now()].map(|time| strings::agent_ended("Claude: idle", time));
    assert!(possible.contains(&shown.to_string()), "{shown}");
    fixture.wait(PAUSE, cx);
    fixture.writes(0, WORKS, cx);
    assert_eq!(hint(&fixture, cx), "Claude: working");
}

/// It has no row but the one of its server.
#[gpui_kit::test]
async fn a_tab_without_tmux_is_seen_too(cx: &mut TestAppContext) {
    const DONE: &str = "\x1b]7501;state=done:app=claude-code\x07";
    let (fixture, id, _server, _wire) = listed(&Tmux::new(&[]), cx).await;
    let _other = fixture.shell(id, cx);
    fixture.writes(0, DONE, cx);
    fixture.wait(Duration::from_secs(5), cx);
    assert_eq!(fixture.rows(cx), ["web-01, agents: done"]);
    fixture.update(cx, |main, window, cx| main.select_tab(0, window, cx));
    assert_eq!(fixture.rows(cx), ["web-01, agents: idle"]);
}
