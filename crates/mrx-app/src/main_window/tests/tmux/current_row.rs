//! The mark in the tree of what is on the screen.

use super::super::agents::ASKS;
use super::listed::PAUSE;
use super::*;

/// The sessions of both servers have the same name and the same numbers.
#[gpui_kit::test]
async fn the_mark_goes_with_the_tab_on_the_screen(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_quick, port) = silent_server();
    fixture.quick("connect", port, cx);
    let outer = fixture.folder(None, "Prod", cx);
    let inner = fixture.folder(Some(outer), "EU", cx);
    let tmux = Tmux::new(&[(3, "billing")]);
    let [(first, _first), (second, _second)] = ["web-01", "web-02"].map(|name| {
        let (server, port) = silent_server();
        let id = fixture.here(Some(inner), name, port, cx);
        // Nothing of the tree is on the screen yet.
        if name == "web-01" {
            assert_eq!(fixture.current_rows(cx), [0_usize; 0]);
        }
        let wire = fixture.shell(id, cx);
        wire.find(&tmux, cx);
        ((id, port), (wire, server))
    });
    for folder in ["Prod", "EU"] {
        if !fixture.has_row("web-01", cx) {
            fixture.select(folder, cx);
            fixture.press("right", cx);
        }
    }
    let rows = ["Prod", "EU", "web-01", "billing", "web-02", "billing"];
    assert_eq!(fixture.rows(cx), rows);
    assert_eq!(
        fixture.current_rows(cx),
        [4],
        "a shell has no row of its own"
    );
    fixture.client("billing", 4711, &tmux, cx);
    assert_eq!(fixture.current_rows(cx), [3]);

    // It is no selection, and does not move one.
    fixture.select("web-02", cx);
    for (tab, row) in [(1, 2), (2, 4), (3, 3)] {
        fixture.show_tab(tab, cx);
        assert_eq!(fixture.current_rows(cx), [row], "tab {tab}");
        let port = second.1.to_string();
        assert_eq!(fixture.value_of("prop-port", cx), port);
    }
    fixture.writes(2, ASKS, cx);
    fixture.show_tab(2, cx);
    assert_eq!(fixture.current_rows(cx), [5], "the agent in the tab");
    fixture.show_tab(3, cx);
    fixture.wait(PAUSE, cx);
    assert_eq!(fixture.current_rows(cx), [3]);

    // What is closed stands for what is in it, from the inside to the outside.
    for (closed, row) in [("web-01", 2), ("EU", 1), ("Prod", 0)] {
        fixture.select(closed, cx);
        fixture.press("left", cx);
        assert_eq!(fixture.current_rows(cx), [row], "{closed}");
    }
    fixture.show_tab(0, cx);
    assert_eq!(fixture.current_rows(cx), [0_usize; 0], "a quick connection");

    // Under the same numbers another account has another session.
    fixture.show_tab(3, cx);
    // Its label says who waits in it.
    let top = fixture.rows(cx).remove(0);
    fixture.select(&top, cx);
    for key in ["right", "down", "right", "down", "right"] {
        fixture.press(key, cx);
    }
    assert_eq!(fixture.current_rows(cx), [3]);
    fixture.set(first.0, cx, |own| own.user = Some("root".into()));
    assert_eq!(fixture.current_rows(cx), [2]);
    let wire = fixture.shell(first.0, cx);
    wire.find(&tmux, cx);
    fixture.show_tab(3, cx);
    assert_eq!(fixture.rows(cx)[3], "billing");
    assert_eq!(fixture.current_rows(cx), [2]);
}
