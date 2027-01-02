//! The sessions under their server: what a row says and what can be done with it.

use gpui_kit::test::TestEventExt as _;
use mrx_core::Command;

use super::listed::{PAUSE, listed};
use super::*;

const TWO: [(u32, &str); 2] = [(3, "billing"), (7, "invoices")];

#[gpui_kit::test]
async fn sessions_come_and_go_with_the_answers(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    let wire = fixture.shell(id, cx);
    assert_eq!(fixture.rows(cx), ["web-01"]);
    wire.find(&Tmux::new(&TWO), cx);
    assert_eq!(fixture.rows(cx), ["web-01", "billing", "invoices"]);
    fixture.wait(PAUSE, cx);
    wire.find(&Tmux::new(&TWO[1..]), cx);
    assert_eq!(fixture.rows(cx), ["web-01", "invoices"]);
    fixture.wait(PAUSE, cx);
    wire.find(&Tmux::new(&[]), cx);
    assert_eq!(fixture.rows(cx), ["web-01"]);
}

/// Anybody on the server can choose the name, also one that hides what is around it.
#[gpui_kit::test]
async fn a_new_name_keeps_the_row_and_the_selection(cx: &mut TestAppContext) {
    let (fixture, _, _server, wire) = listed(&Tmux::new(&TWO), cx).await;
    fixture.select("invoices", cx);
    fixture.wait(PAUSE, cx);
    let now = Tmux::new(&[(1, "another"), (3, "billing"), (7, "in\u{202e}voices")]);
    wire.find(&now, cx);
    let rows = ["web-01", "another", "billing", "in\u{fffd}voices"];
    assert_eq!(fixture.rows(cx), rows);
    assert!(!fixture.accessibility_tree(cx).contains('\u{202e}'));
    fixture.press("enter", cx);
    assert_eq!(fixture.titles(cx), ["web-01", "in\u{fffd}voices"]);
}

#[gpui_kit::test]
async fn a_row_says_who_shows_the_session(cx: &mut TestAppContext) {
    let clients = |clients: &[(u32, u32)]| Tmux {
        clients: clients.to_vec(),
        ..Tmux::new(&TWO)
    };
    let (fixture, _, _server, first) = listed(&clients(&[(99, 7)]), cx).await;
    assert_eq!(fixture.rows(cx), ["web-01", "billing", "invoices, in use"]);
    let (tab, second) = fixture.client("billing", 4711, &clients(&[(99, 7)]), cx);
    let open = ["web-01", "billing, open", "invoices, in use"];
    assert_eq!(fixture.rows(cx), open);
    for (row, hint) in [
        (1_usize, strings::SESSION_OPEN_HINT),
        (2, strings::SESSION_IN_USE_HINT),
    ] {
        let icon = fixture.window(cx, |window, _| {
            window.find(("session-state", row)).bounds().center()
        });
        fixture.window(cx, |window, cx| window.pointer_move(icon, None, cx));
        fixture.wait(Duration::from_secs(1), cx);
        fixture.frame(cx);
        assert_eq!(fixture.value_of("whole-text", cx), hint);
    }
    fixture.wait(PAUSE, cx);
    first.find(&clients(&[(99, 7), (4711, 3)]), cx);
    assert_eq!(fixture.rows(cx), open);
    assert_eq!(second.polls(), 0, "one connection is enough");

    // Our own client is not somebody else, also when it has only just gone.
    fixture.close_tab(tab, cx);
    assert_eq!(fixture.rows(cx), ["web-01", "billing", "invoices, in use"]);
    fixture.close_tab(0, cx);
    let gone = ["web-01", "billing, disconnected", "invoices, disconnected"];
    assert_eq!(fixture.rows(cx), gone);
    let captions = fixture.window(cx, |window, _| window.find_all("caption").len());
    assert_eq!(captions, 2);
    // They are still good for a double click, and nothing asks for them.
    fixture.double_click_row("billing, disconnected", cx);
    assert_eq!(fixture.titles(cx), ["billing"]);
    assert_eq!(fixture.state(0, cx), "connecting");
}

#[gpui_kit::test]
async fn without_answers_the_rows_say_so(cx: &mut TestAppContext) {
    for sessions in [&TWO[..1], &[]] {
        let (fixture, _, _server, wire) = listed(&Tmux::new(sessions), cx).await;
        let before = fixture.rows(cx);
        for _ in 0..3 {
            assert_eq!(fixture.rows(cx), before);
            fixture.wait(PAUSE, cx);
            wire.answer(Err(ExecError::Timeout), cx);
        }
        let rows = match sessions.is_empty() {
            true => vec!["web-01, no data"],
            false => vec!["web-01", "billing, no data"],
        };
        assert_eq!(fixture.rows(cx), rows);
        fixture.wait(PAUSE, cx);
        assert_eq!(wire.polls(), 0, "now more seldom");
        fixture.wait(PAUSE * 9, cx);
        wire.find(&Tmux::new(sessions), cx);
        assert_eq!(fixture.rows(cx), before);
    }
}

/// Nothing that is for the nodes of the document may reach the server through its session.
#[gpui_kit::test]
async fn a_session_is_no_node(cx: &mut TestAppContext) {
    let (fixture, id, _server, _wire) = listed(&Tmux::new(&TWO), cx).await;
    let other = fixture.server(None, "db-01", cx);
    fixture.select("db-01", cx);
    fixture.select("billing", cx);
    let port = fixture.own(id, cx).port.unwrap().to_string();
    assert_eq!(fixture.value_of("prop-port", cx), port, "of the server");
    let rows = fixture.rows(cx);
    for key in ["f2", "delete"] {
        fixture.press(key, cx);
        assert!(
            !fixture.has_dialog(cx) && !fixture.has("rename", cx),
            "{key}"
        );
    }
    for command in [strings::RENAME, strings::DUPLICATE, strings::DELETE] {
        fixture.click("tree-menu", cx);
        fixture.frame(cx);
        fixture.choose_item(command, cx);
        assert!(
            !fixture.has_dialog(cx) && !fixture.has("rename", cx),
            "{command}"
        );
        fixture.press("escape", cx);
        fixture.select("billing", cx);
    }
    assert_eq!(
        fixture.menu_of("billing", cx),
        [strings::OPEN, strings::PIN, strings::END_SESSION]
    );

    // It is not taken, and takes nothing.
    fixture.take("billing", cx);
    assert_eq!(fixture.marked_at("db-01", 0.9, cx), None);
    fixture.drop_at("db-01", 0.9, cx);
    fixture.take("db-01", cx);
    assert_eq!(fixture.marked_at("web-01", 0.2, cx), Some(id));
    assert_eq!(
        fixture.marked_at("web-01", 0.5, cx),
        None,
        "it is no folder"
    );
    assert_eq!(fixture.marked_at("billing", 0.5, cx), None);
    fixture.drop_at("billing", 0.5, cx);
    assert_eq!(fixture.rows(cx), rows);
    let top = fixture.document(cx, |all| all.tree.children(None).to_vec());
    assert_eq!(top, [id, other]);
}

impl Fixture {
    /// Clicks on the arrow before the name.
    fn fold(&self, name: &str, cx: &mut TestAppContext) {
        let at = gpui_kit::point(px(12.), self.row_at(name, 0.5, cx).y);
        self.click_at(at, gpui_kit::MouseButton::Left, cx);
    }
}

#[gpui_kit::test]
async fn a_server_is_folded_until_the_program_ends(cx: &mut TestAppContext) {
    let (fixture, id, _server, wire) = listed(&Tmux::new(&TWO), cx).await;
    fixture.select("billing", cx);
    fixture.fold("web-01", cx);
    assert_eq!(fixture.rows(cx), ["web-01"]);
    // Enter is for the server now, and does not unfold it.
    fixture.press("enter", cx);
    assert_eq!(fixture.titles(cx), ["web-01", "web-01"]);
    fixture.wait(PAUSE, cx);
    wire.find(&Tmux::new(&[(9, "new")]), cx);
    assert_eq!(fixture.rows(cx), ["web-01"]);
    assert!(fixture.document(cx, |all| all.session.expanded.is_empty()));
    fixture.fold("web-01", cx);
    assert_eq!(fixture.rows(cx), ["web-01", "new"]);
    fixture.select("web-01", cx);
    for (key, rows) in [("left", &["web-01"][..]), ("right", &["web-01", "new"])] {
        fixture.press(key, cx);
        assert_eq!(fixture.rows(cx), rows, "{key}");
    }
    fixture.press("enter", cx);
    assert_eq!(fixture.tabs(cx), 3);
    assert_eq!(fixture.rows(cx), ["web-01", "new"]);
    fixture.run(Command::Remove { id }, cx);
    assert!(fixture.rows(cx).is_empty());
}

#[gpui_kit::test]
async fn a_search_finds_servers_and_shows_their_sessions(cx: &mut TestAppContext) {
    let (fixture, _, _server, _wire) = listed(&Tmux::new(&TWO), cx).await;
    fixture.server(None, "db-01", cx);
    fixture.type_into("tree-search", "billing", cx);
    assert!(fixture.rows(cx).is_empty());
    fixture.replace_text("tree-search", "web", cx);
    assert_eq!(fixture.rows(cx), ["web-01", "billing", "invoices"]);
}
