//! The button and the tabs that say which agent waits.

use gpui_kit::{Pixels, Point};

use super::super::agents::ASKS;
use super::going::{on_screen, two};
use super::listed::listed;
use super::*;

const BUTTON: &str = "waiting-agents";
const ASKING: &str = "Claude: needs your answer (question)";
const WORKS: &str = "\x1b]7501;state=working:app=claude-code\x07";

impl Fixture {
    fn middle_of_all_tabs(&self, cx: &mut TestAppContext) -> Point<Pixels> {
        self.frame(cx);
        self.window(cx, |window, _| window.find("all-tabs").bounds().center())
    }

    /// Whether the tab with this number is marked, over its whole width.
    fn is_marked(&self, index: usize, cx: &mut TestAppContext) -> bool {
        self.frame(cx);
        let (id, tab) = self.main.read_with(cx, |main, _| {
            let tab = main.tab_scroll.bounds_for_item(index).unwrap();
            (main.tabs.iter().nth(index).unwrap().id, tab)
        });
        self.window(cx, |window, _| {
            let Some(line) = window.try_find(("tab-waits", id)) else {
                return false;
            };
            let line = line.bounds();
            assert!(line.left() <= tab.left() + px(2.) && line.right() >= tab.right() - px(2.));
            assert!(
                (line.bottom() - tab.bottom()).abs() < px(2.),
                "{line:?} {tab:?}"
            );
            true
        })
    }
}

#[gpui_kit::test]
async fn the_button_names_those_that_wait_and_leads_to_them(cx: &mut TestAppContext) {
    let (fixture, _, _server, [wire, _]) = on_screen(&two(), cx).await;
    fixture.writes(0, ASKS, cx);
    let expected = [
        "3 agents are waiting (Ctrl+Shift+J)",
        "Claude in session \"billing\" on web-01",
        "Codex in session \"billing\" on web-01",
        "Claude in tab \"web-01\"",
    ];
    assert_eq!(fixture.label_of(BUTTON, cx), expected.join("\n"));
    for pane in [300, 301] {
        fixture.click(BUTTON, cx);
        assert_eq!(wire.wanted_pane(), Some(pane));
        wire.pane_is_shown(cx);
    }
    assert_eq!(fixture.active(cx), Some(1));
    fixture.click(BUTTON, cx);
    assert_eq!(fixture.active(cx), Some(0));
}

#[gpui_kit::test]
async fn the_button_is_there_only_while_somebody_waits(cx: &mut TestAppContext) {
    let (fixture, _, _server, _wire) = listed(&Tmux::new(&[]), cx).await;
    let place = fixture.middle_of_all_tabs(cx);
    assert!(!fixture.has(BUTTON, cx));
    fixture.writes(0, ASKS, cx);
    let one = "1 agent is waiting (Ctrl+Shift+J)\nClaude in tab \"web-01\"";
    assert_eq!(fixture.label_of(BUTTON, cx), one);
    assert_eq!(fixture.middle_of_all_tabs(cx), place);
    fixture.writes(0, WORKS, cx);
    fixture.wait(crate::terminal_view::REPORT_PAUSE, cx);
    assert!(!fixture.has(BUTTON, cx));
}

/// Also where the title is cut and where the tab does not fit in the bar.
#[gpui_kit::test]
async fn a_tab_that_waits_is_marked_and_named(cx: &mut TestAppContext) {
    let (fixture, id, _server, _wire) = listed(&Tmux::new(&[]), cx).await;
    let _second = fixture.shell(id, cx);
    let _third = fixture.open_server(id, cx);
    fixture.writes(0, ASKS, cx);
    assert!(fixture.is_marked(0, cx) && !fixture.is_marked(1, cx));
    fixture.show_tab(0, cx);
    assert!(fixture.is_marked(0, cx), "also the one on the screen");
    fixture.click("all-tabs", cx);
    let waits = format!("web-01, {ASKING}");
    let menu = [&waits, "web-01, Connected", "web-01, Connecting…"];
    assert_eq!(fixture.menu(cx), menu);
    let icon = ("menu-agent", 1_u64);
    assert!(fixture.window(cx, |window, _| window.try_find(icon).is_some()));
    fixture.choose_item(menu[1], cx);
    assert_eq!(fixture.active(cx), Some(1));

    // Typed, and the agent has not said yet that it goes on.
    fixture.show_tab(0, cx);
    fixture.window(cx, |window, cx| window.input("y", cx));
    assert!(!fixture.is_marked(0, cx) && !fixture.has(BUTTON, cx));
    fixture.writes(0, ASKS, cx);
    fixture.wait(crate::terminal_view::REPORT_PAUSE, cx);
    assert!(fixture.is_marked(0, cx) && fixture.has(BUTTON, cx));
    fixture.writes(0, WORKS, cx);
    fixture.wait(crate::terminal_view::REPORT_PAUSE, cx);
    assert!(!fixture.is_marked(0, cx));
}
