//! The agents in the tree and on the tabs.

use gpui_kit::test::TestEventExt as _;

use super::listed::{PAUSE, listed};
use super::*;

const ASKS: &str = "needs your answer (permission)";

fn billing_with(windows: u32) -> Tmux {
    Tmux {
        windows,
        ..Tmux::new(&[(3, "billing")])
    }
}

/// One agent is a part of its session, and only several have rows.
#[gpui_kit::test]
async fn an_agent_is_in_the_tree(cx: &mut TestAppContext) {
    let one = billing_with(2).hook(300, "claude", "blocked:permission", 20);
    let (fixture, _, _server, wire) = listed(&one, cx).await;
    let alone = format!("billing, Claude: {ASKS}");
    assert_eq!(fixture.rows(cx), ["web-01", &alone]);
    let two = one.clone().hook(301, "codex", "blocked:maybe", 20);
    fixture.wait(PAUSE, cx);
    wire.find(&two, cx);
    let claude = format!("Claude: {ASKS}, window 1:bash, pane 0");
    let codex = "Codex: maybe waiting, window 2:bash, pane 0";
    let all = format!("billing, agents: {ASKS}");
    assert_eq!(fixture.rows(cx), ["web-01", &all, &claude, codex]);
    assert_eq!(
        fixture.menu_of(codex, cx),
        [strings::OPEN, strings::PIN, strings::END_SESSION]
    );
    // It pins its session.
    fixture.choose_in_menu(codex, strings::PIN, cx);
    assert_eq!(fixture.rows(cx)[1], format!("{all}, pinned"));
    fixture.choose_in_menu(codex, strings::UNPIN, cx);
    // Nothing closes these rows.
    fixture.select(&all, cx);
    fixture.press("left", cx);
    assert_eq!(fixture.rows(cx).len(), 4);

    // It goes, and the session takes its place.
    fixture.select(codex, cx);
    fixture.wait(PAUSE, cx);
    wire.find(&one, cx);
    assert_eq!(fixture.rows(cx), ["web-01", &alone]);
    fixture.press("enter", cx);
    assert_eq!(fixture.titles(cx), ["web-01", "billing"]);
}

/// A narrow tree cuts the row off, and the number of the pane is at its end.
#[gpui_kit::test]
async fn the_whole_row_of_an_agent_is_under_the_pointer(cx: &mut TestAppContext) {
    let mut two = billing_with(2).hook(300, "claude", "blocked:permission", 20);
    two.title = "a window with a long \u{202e}name".into();
    let two = two.hook(301, "codex", "blocked:maybe", 20);
    let (fixture, _, _server, _wire) = listed(&two, cx).await;
    // The rows are: the server, the session and its agents.
    for id in ["agent-place", "agent-status"] {
        fixture.frame(cx);
        let at = fixture.window(cx, |window, _| window.find((id, 2_usize)).bounds().center());
        fixture.window(cx, |window, cx| window.pointer_move(at, None, cx));
        fixture.wait(Duration::from_secs(1), cx);
        fixture.frame(cx);
        let hint = fixture.window(cx, |window, _| {
            window.find("agent-hint").value().map(String::from)
        });
        let place = "Claude, window 1:a window with a long \u{fffd}name, pane 0";
        let expected = format!("{place}\nClaude: {ASKS}");
        assert_eq!(hint.as_deref(), Some(expected.as_str()), "{id}");
    }
}

#[gpui_kit::test]
async fn what_is_folded_has_the_most_important_status(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let outer = fixture.folder(None, "Prod", cx);
    let inner = fixture.folder(Some(outer), "EU", cx);
    let id = fixture.here(Some(inner), "web-01", port, cx);
    let wire = fixture.shell(id, cx);
    let tmux = billing_with(2).hook(300, "codex", "working:none", 20).hook(
        301,
        "claude",
        "blocked:permission",
        20,
    );
    wire.find(&tmux, cx);
    let with = |name: &str| format!("{name}, agents: {ASKS}");
    let expand = |folders: Vec<NodeId>, cx: &mut TestAppContext| {
        let workspace = fixture.workspace(cx).unwrap();
        workspace.update(cx, |workspace, cx| workspace.set_expanded(folders, cx));
        cx.run_until_parked();
    };
    expand(vec![], cx);
    assert_eq!(fixture.rows(cx), [with("Prod")]);
    expand(vec![outer], cx);
    assert_eq!(fixture.rows(cx), ["Prod", &with("EU")]);
    expand(vec![outer, inner], cx);
    let rows = fixture.rows(cx);
    assert_eq!(rows[..4], ["Prod", "EU", "web-01", &with("billing")]);
    fixture.select("web-01", cx);
    fixture.press("left", cx);
    assert_eq!(fixture.rows(cx), ["Prod", "EU", &with("web-01")]);
}

/// Nobody knows what an agent does without an answer of its server.
#[gpui_kit::test]
async fn old_rows_have_no_status(cx: &mut TestAppContext) {
    let tmux = billing_with(1).hook(300, "claude", "blocked:permission", 20);
    let (fixture, id, _server, wire) = listed(&tmux, cx).await;
    let summary = |cx: &mut TestAppContext| {
        let agents = fixture.agents(cx);
        agents.read_with(cx, |agents, _| {
            (agents.of_server(id).is_some(), agents.waiting().len())
        })
    };
    let live = format!("billing, Claude: {ASKS}");
    assert_eq!(summary(cx), (true, 1));
    for _ in 0..3 {
        assert_eq!(fixture.rows(cx), ["web-01", &live]);
        fixture.wait(PAUSE, cx);
        wire.answer(Err(ExecError::Timeout), cx);
    }
    assert_eq!(fixture.rows(cx), ["web-01", "billing, no data"]);
    assert_eq!(summary(cx), (false, 0));
    fixture.wait(PAUSE * 10, cx);
    wire.find(&tmux, cx);
    assert_eq!(fixture.rows(cx), ["web-01", &live]);
    fixture.close_tab(0, cx);
    assert_eq!(fixture.rows(cx), ["web-01", "billing, disconnected"]);
    assert_eq!(summary(cx), (false, 0));
}

#[gpui_kit::test]
async fn a_pause_ends_without_an_answer(cx: &mut TestAppContext) {
    let tmux = billing_with(1).hook(300, "codex", "blocked:maybe", 4);
    let (fixture, _, _server, _wire) = listed(&tmux, cx).await;
    let rows = |status: &str| ["web-01".to_owned(), format!("billing, Codex: {status}")];
    assert_eq!(fixture.rows(cx), rows("maybe working"));
    fixture.wait(Duration::from_millis(5900), cx);
    assert_eq!(fixture.rows(cx), rows("maybe working"));
    fixture.wait(Duration::from_millis(1100), cx);
    assert_eq!(fixture.rows(cx), rows("maybe waiting"));
}

/// What the agent has written is only under the pointer, and it can be anything.
#[gpui_kit::test]
async fn a_tab_says_what_its_agent_does(cx: &mut TestAppContext) {
    let tmux = billing_with(1).hears(300, ["blocked", "question", "Delete \u{202e}it?"]);
    let (fixture, _, _server, _wire) = listed(&tmux, cx).await;
    let asks = "billing, Claude: needs your answer (question)";
    fixture.client(asks, 4711, &tmux, cx);
    assert_eq!(fixture.tabs_aloud(cx), ["web-01", asks]);
    let tree = fixture.accessibility_tree(cx);
    assert!(!tree.contains("Delete") && !tree.contains('\u{202e}'));

    // The second tab has this number.
    let icon = ("tab-agent", 2_u64);
    fixture.frame(cx);
    let at = fixture.window(cx, |window, _| window.find(icon).bounds().center());
    fixture.window(cx, |window, cx| window.pointer_move(at, None, cx));
    fixture.wait(Duration::from_secs(1), cx);
    fixture.frame(cx);
    let hint = fixture.window(cx, |window, _| {
        window.find("agent-hint").value().map(String::from)
    });
    let expected = "Claude: needs your answer (question)\nDelete \u{fffd}it?";
    assert_eq!(hint.as_deref(), Some(expected));

    // Without a connection the tab has only its own state.
    fixture.event(1, SessionEvent::Closed { exit_status: None }, cx);
    assert_eq!(fixture.tabs_aloud(cx), ["web-01", "billing"]);
}

/// The same numbers of another user are another session.
#[gpui_kit::test]
async fn a_tab_of_the_former_login_has_no_status_of_the_new_one(cx: &mut TestAppContext) {
    let tmux = billing_with(1).hook(300, "claude", "blocked:permission", 20);
    let (fixture, id, _server, _wire) = listed(&tmux, cx).await;
    let asks = format!("billing, Claude: {ASKS}");
    fixture.client(&asks, 4711, &tmux, cx);
    assert_eq!(fixture.tabs_aloud(cx), ["web-01", &asks]);
    fixture.set(id, cx, |own| own.user = Some("root".into()));
    fixture.shell(id, cx).find(&tmux, cx);
    assert_eq!(fixture.rows(cx), ["web-01", &asks]);
    assert_eq!(fixture.tabs_aloud(cx), ["web-01", "billing", "web-01"]);
}

impl Fixture {
    /// What a screen reader says of each tab.
    fn tabs_aloud(&self, cx: &mut TestAppContext) -> Vec<String> {
        let tree = self.accessibility_tree(cx);
        let nodes = tree.split("\"aria\": {").skip(1);
        let tabs = nodes.filter(|node| node.contains("\"role\": \"Tab\""));
        let label = |node: &str| {
            let label = node.split("\"label\": \"").nth(1)?;
            Some(label.split('"').next()?.to_owned())
        };
        tabs.filter_map(label).collect()
    }
}
