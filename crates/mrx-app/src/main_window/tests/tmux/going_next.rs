//! "Next waiting agent", from the keys and the menu.

use super::super::agents::ASKS;
use super::going::{OURS, on_screen, two};
use super::listed::{PAUSE, listed};
use super::*;
use crate::main_window::NextAgent;

const NEXT: &str = "ctrl-shift-j";
const NOBODY: &str = "No agent is waiting for you.";

/// The one that has waited longest is in this state now.
fn three(longest: &str) -> Tmux {
    let tmux = Tmux {
        windows: 5,
        clients: vec![(OURS, 3)],
        ..Tmux::new(&[(3, "billing")])
    };
    tmux.hook(300, "claude", "blocked:question", 60)
        .hook(301, "qwen", longest, 90_000)
        .hook(302, "claude", "blocked:permission", 20)
        // These do not surely wait.
        .hook(303, "codex", "blocked:maybe", 100_000)
        .hook(304, "codex", "working:none", 20)
}

#[gpui_kit::test]
async fn the_key_goes_round_those_that_wait(cx: &mut TestAppContext) {
    let (fixture, _, _server, [wire, client]) = on_screen(&three("blocked:permission"), cx).await;
    for (key, pane) in [(NEXT, 301), (NEXT, 300), ("ctrl-shift-о", 302), (NEXT, 301)] {
        fixture.press(key, cx);
        assert_eq!(wire.wanted_pane(), Some(pane), "{key}");
        wire.pane_is_shown(cx);
    }
    // Nothing of it goes to the program in the terminal.
    assert_eq!((wire.sent(), client.sent()), (String::new(), String::new()));

    // The last one has got its answer.
    fixture.wait(PAUSE, cx);
    wire.find(&three("working:none"), cx);
    for pane in [300, 302, 300] {
        fixture.click("tree-menu", cx);
        fixture.choose_item("Next waiting agent", cx);
        assert_eq!(wire.wanted_pane(), Some(pane));
        wire.pane_is_shown(cx);
    }
}

/// The same key has a second name for a Russian layout. A menu must not show that one.
#[gpui_kit::test]
async fn the_menu_shows_the_latin_key(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let keys = fixture.window(cx, |window, _| {
        let actions: [&dyn gpui_kit::Action; 2] = [&NextAgent, &FindInTerminal];
        actions.map(|action| {
            let shown = window.highest_precedence_binding_for_action(action);
            shown.unwrap().keystrokes()[0].key().to_owned()
        })
    });
    assert_eq!(keys, ["j", "f"]);
}

#[gpui_kit::test]
async fn a_tab_without_tmux_takes_part(cx: &mut TestAppContext) {
    let (fixture, _, _server, [wire, _]) = on_screen(&two(), cx).await;
    fixture.writes(0, ASKS, cx);
    let mut seen = Vec::new();
    for _ in 0..3 {
        fixture.press(NEXT, cx);
        if wire.polls() == 0 {
            assert_eq!(fixture.active(cx), Some(0));
            seen.push(0);
        } else {
            assert_eq!(fixture.active(cx), Some(1));
            seen.extend(wire.wanted_pane());
            wire.pane_is_shown(cx);
        }
    }
    assert_eq!(seen, [300, 301, 0], "it asks since a moment");
}

#[gpui_kit::test]
async fn without_a_waiting_agent_the_window_says_so(cx: &mut TestAppContext) {
    let tmux = Tmux::new(&[(3, "billing")]).hook(300, "codex", "blocked:maybe", 20);
    let (fixture, _, _server, wire) = listed(&tmux, cx).await;
    fixture.press(NEXT, cx);
    assert!(fixture.is_told(NOBODY, cx));
    assert_eq!((fixture.tabs(cx), wire.polls()), (1, 0));
    assert_eq!(wire.sent(), "");
}

#[gpui_kit::test]
async fn an_open_question_keeps_the_key(cx: &mut TestAppContext) {
    let mut shared = two();
    shared.clients.push((99, 3));
    let (fixture, _, _server, [wire, _]) = on_screen(&shared, cx).await;
    fixture.press(NEXT, cx);
    assert!(fixture.has_dialog(cx));
    fixture.press(NEXT, cx);
    fixture.press("escape", cx);
    assert!(!fixture.has_dialog(cx));
    assert_eq!(wire.polls(), 0);
}
