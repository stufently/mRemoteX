//! The agents of tabs without tmux in the tree, and the bell of what is folded.

use gpui_kit::test::TestEventExt as _;
use gpui_kit::{MouseButton, Pixels, Point};

use super::super::agents::ASKS;
use super::going::{OURS, two};
use super::listed::listed;
use super::*;
use crate::main_window::TICK;

const ROW: &str = "web-01, Claude: needs your answer (question), tab";
const WORKS: &str = "\x1b]7501;state=working:app=claude-code\x07";

impl Fixture {
    fn bell(&self, row: usize, cx: &mut TestAppContext) -> Point<Pixels> {
        self.frame(cx);
        let icon = ("agent-status", row);
        self.window(cx, |window, _| window.find(icon).bounds().center())
    }

    /// What is under the pointer there.
    fn hint_at(&self, at: Point<Pixels>, cx: &mut TestAppContext) -> Option<String> {
        self.window(cx, |window, cx| window.pointer_move(at, None, cx));
        self.wait(Duration::from_secs(1), cx);
        self.frame(cx);
        self.window(cx, |window, _| {
            let hint = window.try_find("agent-hint")?;
            hint.value().map(String::from)
        })
    }
}

#[gpui_kit::test]
async fn an_agent_in_a_tab_has_a_row(cx: &mut TestAppContext) {
    let (fixture, id, _server, _wire) = listed(&Tmux::new(&[(3, "billing")]), cx).await;
    let _second = fixture.shell(id, cx);
    assert_eq!(fixture.rows(cx), ["web-01", "billing"]);
    fixture.writes(0, ASKS, cx);
    assert_eq!(fixture.rows(cx), ["web-01", ROW, "billing"]);
    assert_eq!(fixture.menu_of(ROW, cx), [strings::OPEN]);
    fixture.double_click_row(ROW, cx);
    assert_eq!((fixture.tabs(cx), fixture.active(cx)), (2, Some(0)));
    fixture.show_tab(1, cx);
    fixture.select(ROW, cx);
    fixture.press("enter", cx);
    assert_eq!((fixture.tabs(cx), fixture.active(cx)), (2, Some(0)));

    // A program there sets the title whenever it likes.
    fixture.writes(0, "\x1b]0;fix \u{202e}it\x07", cx);
    fixture.wait(TICK, cx);
    let row = ROW.replacen("web-01", "web-01 — fix it", 1);
    assert_eq!(fixture.rows(cx), ["web-01", &row, "billing"]);
    fixture.writes(0, WORKS, cx);
    fixture.wait(TICK, cx);
    let works = "web-01 — fix it, Claude: working, tab";
    assert_eq!(fixture.rows(cx), ["web-01", works, "billing"]);
    // The rows have the order of the tabs.
    fixture.writes(1, ASKS, cx);
    assert_eq!(fixture.rows(cx), ["web-01", works, ROW, "billing"]);
    fixture.update(cx, |main, window, cx| main.move_tab(0, 1, window, cx));
    assert_eq!(fixture.rows(cx), ["web-01", ROW, works, "billing"]);
    fixture.close_tab(1, cx);
    assert_eq!(fixture.rows(cx), ["web-01", ROW, "billing"]);
}

/// The one on the other server has waited longer.
#[gpui_kit::test]
async fn the_bell_names_those_below_and_leads_to_them(cx: &mut TestAppContext) {
    let tmux = Tmux {
        clients: vec![(OURS, 3)],
        ..two()
    };
    let (fixture, _, _server, _wire) = listed(&tmux, cx).await;
    let folder = fixture.folder(None, "Prod", cx);
    let (_other, port) = silent_server();
    let id = fixture.here(Some(folder), "db-01", port, cx);
    let _db = fixture.shell(id, cx);
    let _second = fixture.shell(id, cx);
    fixture.writes(1, ASKS, cx);
    let asks = "agents: needs your answer (question)";
    let named = format!("{asks}\nClaude in tab \"db-01\"");

    // The folder is closed, and it is the last row.
    let rows = fixture.rows(cx);
    assert_eq!(rows.last(), Some(&format!("Prod, {asks}")));
    let bell = fixture.bell(rows.len() - 1, cx);
    assert_eq!(fixture.hint_at(bell, cx), Some(named.clone()));
    for _ in 0..2 {
        fixture.click_at(bell, MouseButton::Left, cx);
        assert_eq!((fixture.tabs(cx), fixture.active(cx)), (3, Some(1)));
        fixture.show_tab(0, cx);
    }
    assert_eq!(fixture.rows(cx), rows, "nothing opens or closes");

    fixture.select(&format!("Prod, {asks}"), cx);
    fixture.press("right", cx);
    assert!(fixture.has_row("db-01, Claude: needs your answer (question), tab", cx));
    fixture.select("db-01", cx);
    fixture.press("left", cx);
    let rows = fixture.rows(cx);
    assert_eq!(rows.last(), Some(&format!("db-01, {asks}")));
    let bell = fixture.bell(rows.len() - 1, cx);
    assert_eq!(fixture.hint_at(bell, cx), Some(named));
    fixture.click_at(bell, MouseButton::Left, cx);
    assert_eq!((fixture.tabs(cx), fixture.active(cx)), (3, Some(1)));
}
