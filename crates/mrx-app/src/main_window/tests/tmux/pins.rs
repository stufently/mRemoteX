//! Pinned sessions in the tree.

use mrx_core::SavedTab;

use super::listed::{PAUSE, listed};
use super::*;

/// A pin is for the server and the real name: launchers make their sessions again and again.
#[gpui_kit::test]
async fn a_pinned_session_stands_first_also_when_it_is_made_again(cx: &mut TestAppContext) {
    let three = [
        (3, "billing"),
        (5, "in\u{202d}voices"),
        (7, "in\u{202e}voices"),
    ];
    let (fixture, id, _server, wire) = listed(&Tmux::new(&three), cx).await;
    let [plain, pinned] = ["in\u{fffd}voices", "in\u{fffd}voices, pinned"];
    assert_eq!(fixture.rows(cx), ["web-01", "billing", plain, plain]);
    // The last one of the two that look the same.
    fixture.select("billing", cx);
    fixture.press("down", cx);
    fixture.press("down", cx);
    fixture.press("shift-f10", cx);
    fixture.frame(cx);
    fixture.choose_item(strings::PIN, cx);
    let first = ["web-01", pinned, "billing", plain];
    assert_eq!(fixture.rows(cx), first);
    let icons = fixture.window(cx, |window, _| window.find_all("pinned").len());
    assert_eq!(icons, 1);
    // Still the selected one.
    fixture.press("enter", cx);
    let (tabs, _) = fixture.saved_tabs(cx);
    assert!(matches!(&tabs[1], SavedTab::Tmux { session, .. } if session.id == 7));
    fixture.close_tab(1, cx);

    // Away, and back after a restart of the server with other numbers.
    fixture.wait(PAUSE, cx);
    wire.find(&Tmux::new(&three[..2]), cx);
    assert_eq!(fixture.rows(cx), ["web-01", "billing", plain]);
    fixture.wait(PAUSE, cx);
    let again = Tmux {
        start: 1_798_300_150,
        created: 1_798_300_160,
        ..Tmux::new(&[
            (0, "billing"),
            (1, "in\u{202d}voices"),
            (2, "in\u{202e}voices"),
        ])
    };
    wire.find(&again, cx);
    assert_eq!(fixture.rows(cx), first);

    // Without a connection, and after a restart of the program.
    fixture.close_tab(0, cx);
    fixture.choose_in_menu("billing, disconnected", strings::PIN, cx);
    let old = ["billing", "in\u{fffd}voices"].map(|name| format!("{name}, disconnected, pinned"));
    assert_eq!(fixture.rows(cx)[1..3], old);
    let dir = fixture.quit(cx);
    let fixture = Fixture::with_folder(dir, cx).await;
    let wire = fixture.shell(id, cx);
    wire.find(&again, cx);
    let both = ["web-01", "billing, pinned", pinned, plain];
    assert_eq!(fixture.rows(cx), both);
    fixture.choose_in_menu(pinned, strings::UNPIN, cx);
    assert_eq!(
        fixture.rows(cx),
        ["web-01", "billing, pinned", plain, plain]
    );

    // The pin stays with the name, not with the session.
    fixture.wait(PAUSE, cx);
    wire.find(&Tmux::new(&[(1, "another"), (3, "renamed")]), cx);
    assert_eq!(fixture.rows(cx), ["web-01", "another", "renamed"]);
}

/// What you work with must not hide among the other sessions of a server.
#[gpui_kit::test]
async fn open_sessions_stand_before_the_others(cx: &mut TestAppContext) {
    let tmux = Tmux::new(&[(1, "api"), (2, "billing"), (3, "invoices"), (4, "web")]);
    let (fixture, _id, _server, _wire) = listed(&tmux, cx).await;
    let rows = |cx: &mut TestAppContext| fixture.rows(cx)[1..].to_vec();
    let (web, _web) = fixture.client("web", 4711, &tmux, cx);
    fixture.client("invoices", 4712, &tmux, cx);
    let open = ["invoices, open", "web, open", "api", "billing"];
    assert_eq!(rows(cx), open, "in the order of the server");
    fixture.choose_in_menu("billing", strings::PIN, cx);
    let pinned = ["billing, pinned", "invoices, open", "web, open", "api"];
    assert_eq!(rows(cx), pinned);
    fixture.close_tab(web, cx);
    let closed = ["billing, pinned", "invoices, open", "api", "web"];
    assert_eq!(rows(cx), closed);
}
