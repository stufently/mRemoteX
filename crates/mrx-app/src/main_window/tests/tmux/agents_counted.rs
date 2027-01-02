//! Which agents count, and which one has waited longest.

use mrx_agent::{PaneId, Status};
use mrx_core::Agent;

use super::super::agents::ASKS;
use super::listed::{PAUSE, listed};
use super::*;
use crate::agents::waiting::Place;

fn pane(server: NodeId, pane: u32) -> Place {
    Place::Pane(PaneId {
        server,
        server_pid: 812,
        server_start: 1_798_300_000,
        pane,
    })
}

impl Fixture {
    fn waiting(&self, cx: &TestAppContext) -> Vec<(Agent, Place)> {
        let agents = self.agents(cx);
        agents.read_with(cx, |agents, _| {
            let waiting = agents.waiting().into_iter();
            waiting.map(|agent| (agent.agent, agent.place)).collect()
        })
    }
}

/// tmux 3.9 in a tab without tmux tells that tab what the agent in its pane says.
#[gpui_kit::test]
async fn an_agent_in_a_tab_counts_once(cx: &mut TestAppContext) {
    let (fixture, id, _server, wire) = listed(&Tmux::new(&[]), cx).await;
    fixture.writes(0, ASKS, cx);
    let tab = (Agent::Claude, Place::Tab(1));
    assert_eq!(fixture.waiting(cx), [tab]);
    let of_tab = "web-01, Claude: needs your answer (question), tab";
    assert_eq!(fixture.rows(cx), ["web-01", of_tab]);

    let inside = Tmux {
        clients: vec![(99, 3)],
        ..Tmux::new(&[(3, "billing")])
    };
    let claude = inside.clone().hears(300, ["blocked", "question", ""]);
    fixture.wait(PAUSE, cx);
    wire.find(&claude, cx);
    assert_eq!(fixture.waiting(cx), [(Agent::Claude, pane(id, 300))]);
    assert_eq!(
        fixture.rows(cx),
        [
            "web-01",
            "billing, Claude: needs your answer (question), in use"
        ]
    );

    // Nobody is lost for another Claude: one that works, one that a hook tells of, which only tmux
    // without the state has, and one for two tabs.
    let works = inside.clone().hears(300, ["working", "", ""]);
    let old = inside.clone().hook(300, "claude", "blocked:question", 20);
    for (other, count) in [(&works, 1), (&old, 2), (&claude, 1)] {
        fixture.wait(PAUSE, cx);
        wire.find(other, cx);
        let waiting = fixture.waiting(cx);
        assert_eq!(waiting.len(), count);
        assert_eq!(waiting.contains(&tab), !std::ptr::eq(other, &claude));
    }
    let _second = fixture.shell(id, cx);
    fixture.writes(1, ASKS, cx);
    assert_eq!(fixture.waiting(cx).len(), 3);
    fixture.close_tab(1, cx);
    assert_eq!(fixture.waiting(cx).len(), 1);

    // Other agents than that one, and a client that is one of our tabs.
    let codex = inside.clone().hook(300, "codex", "working:none", 20);
    fixture.wait(PAUSE, cx);
    wire.find(&codex, cx);
    assert_eq!(fixture.waiting(cx), [tab]);
    assert_eq!(fixture.rows(cx)[1], of_tab);
    let row = fixture.rows(cx)[2].clone();
    let ours = Tmux {
        clients: vec![(4711, 3)],
        ..claude
    };
    fixture.client(&row, 4711, &ours, cx);
    fixture.wait(PAUSE, cx);
    wire.find(&ours, cx);
    assert_eq!(fixture.waiting(cx).len(), 2);
}

#[gpui_kit::test]
async fn sessions_of_one_group_have_the_same_agent(cx: &mut TestAppContext) {
    let tmux = Tmux {
        group: Some(3),
        ..Tmux::new(&[(3, "billing"), (7, "billing-2")])
    };
    let tmux = tmux.hook(300, "claude", "blocked:question", 20);
    let (fixture, id, _server, _wire) = listed(&tmux, cx).await;
    let asks = "Claude: needs your answer (question)";
    let rows = [
        "web-01".to_owned(),
        format!("billing, {asks}"),
        format!("billing-2, {asks}"),
    ];
    assert_eq!(fixture.rows(cx), rows);
    assert_eq!(fixture.waiting(cx), [(Agent::Claude, pane(id, 300))]);

    // The one that a tab shows is named, and a click goes there.
    fixture.client(&rows[2], 4711, &tmux, cx);
    let named = fixture.label_of("waiting-agents", cx);
    assert!(
        named.ends_with("Claude in session \"billing-2\" on web-01"),
        "{named}"
    );
    fixture.show_tab(0, cx);
    fixture.click("waiting-agents", cx);
    assert_eq!((fixture.tabs(cx), fixture.active(cx)), (2, Some(1)));
}

#[gpui_kit::test]
async fn the_one_that_waits_longest_is_the_first(cx: &mut TestAppContext) {
    let tmux = Tmux {
        windows: 5,
        ..Tmux::new(&[(3, "billing")])
    };
    let first = tmux
        .hook(300, "claude", "blocked:question", 60)
        .hook(301, "qwen", "blocked:permission", 90_000)
        .hook(302, "claude", "blocked:permission", 20)
        // These do not surely wait for a person.
        .hook(303, "codex", "blocked:maybe", 100_000)
        .runs(304, "agy");
    let (fixture, id, _server, wire) = listed(&first, cx).await;
    let old = [
        (Agent::Qwen, pane(id, 301)),
        (Agent::Claude, pane(id, 300)),
        (Agent::Claude, pane(id, 302)),
    ];
    assert_eq!(fixture.waiting(cx), old);
    let summary = fixture
        .agents(cx)
        .read_with(cx, |agents, _| agents.of_server(id));
    assert!(matches!(summary, Some((Status::NeedsInput(_), false))));

    fixture.wait(PAUSE, cx);
    let next = Tmux {
        now: first.now + 3,
        ..first
    };
    wire.find(&next.hook(304, "antigravity", "blocked:question", 1), cx);
    let last = (Agent::Antigravity, pane(id, 304));
    assert_eq!(fixture.waiting(cx), [&old[..], &[last]].concat());
}
