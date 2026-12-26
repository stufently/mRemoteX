//! Quick connections, and how they get into the tree.

use mrx_core::{AuthKind, Props, SavedTab, SecretKind};

use super::*;

#[gpui_kit::test]
async fn a_quick_connection_needs_an_address_and_a_user(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    for (address, problem) in [
        ("", "Enter the address of a server"),
        ("web-01:0", "The port must be"),
        // The field shows what is typed.
        ("admin:hunter2@web-01", "The password is asked for later"),
    ] {
        fixture.replace_text("address", address, cx);
        fixture.click("connect", cx);
        let shown = fixture.problem(cx).unwrap();
        assert!(shown.contains(problem), "{address}: {shown}");
        assert!(!shown.contains("hunter2"));
        assert!(!fixture.has_dialog(cx));
    }
    fixture.replace_text("address", &format!("127.0.0.1:{port}"), cx);
    fixture.press("enter", cx);
    assert_eq!(fixture.problem(cx), None);
    assert!(fixture.has_dialog(cx));
    fixture.type_into("quick-secret", "hunter2", cx);
    fixture.press("enter", cx);
    assert!(!fixture.has("quick-problem", cx), "too fast");
    fixture.press_enter_later(cx);
    assert!(fixture.has("quick-problem", cx));
    assert_eq!(fixture.tabs(cx), 0);
    // The keyboard is where the user belongs.
    fixture.window(cx, |window, cx| window.input("admin", cx));
    fixture.press("enter", cx);
    assert!(!fixture.has_dialog(cx));
    assert_eq!(fixture.tabs(cx), 1);
    let expected = SavedTab::Address {
        host: "127.0.0.1".into(),
        port,
        user: "admin".into(),
    };
    fixture.main.read_with(cx, |main, _| {
        assert_eq!(main.tabs.active_tab().unwrap().origin.saved, expected);
    });
    assert_eq!(fixture.value_of("address", cx), "");
}

#[gpui_kit::test]
async fn closing_the_quick_login_connects_nothing(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    for close in [true, false] {
        fixture.replace_text("address", "admin@127.0.0.1", cx);
        fixture.click("connect", cx);
        match close {
            true => fixture.click("quick-cancel", cx),
            false => fixture.press("escape", cx),
        }
        assert!(!fixture.has_dialog(cx));
        assert_eq!(fixture.tabs(cx), 0);
    }
}

#[gpui_kit::test]
async fn a_quick_connection_is_saved_only_if_the_user_wants_it(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (_server, port) = silent_server();
    fixture.quick("connect", port, cx);
    fixture.event(0, SessionEvent::Connected, cx);
    assert!(fixture.rows(cx).is_empty(), "the box is off at first");

    fixture.type_into("address", &format!("admin@127.0.0.1:{port}"), cx);
    fixture.click("connect-many", cx);
    fixture.type_into("quick-secret", "hunter2", cx);
    fixture.click("quick-save", cx);
    fixture.choose("quick-connect", cx);
    assert!(fixture.rows(cx).is_empty(), "nobody knows whether it works");
    for index in 1..=10 {
        fixture.attach(index, cx);
        fixture.event(index, SessionEvent::Connected, cx);
    }
    assert_eq!(fixture.rows(cx), ["127.0.0.1"], "ten tabs are one server");
    let id = fixture.document(cx, |document| document.tree.children(None)[0]);
    let own = fixture.own(id, cx);
    let expected = Props {
        port: Some(port),
        user: Some("admin".into()),
        auth: Some(AuthKind::Password),
        ..Props::default()
    };
    assert!(own == expected);
    assert_eq!(fixture.saved_secret(id, SecretKind::Password, cx), None);
    fixture.main.read_with(cx, |main, _| {
        let saved: Vec<_> = main.tabs.iter().map(|tab| &tab.origin.saved).collect();
        assert_eq!(*saved[1], SavedTab::Server(id));
        assert!(matches!(saved[2], SavedTab::Address { .. }));
    });
}

/// It asks every time: nothing of the login was kept.
#[gpui_kit::test]
async fn a_quick_connection_asks_again_before_it_reconnects(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    fixture.quick("connect", port, cx);
    assert!(super::line::has_connection(&server));
    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    fixture.press_enter_later(cx);
    assert_eq!(fixture.value_of("quick-user", cx), "admin");
    assert_eq!(fixture.value_of("quick-secret", cx), "");
    assert!(!super::line::has_connection(&server));
    fixture.type_into("quick-secret", "hunter2", cx);
    fixture.press_enter_later(cx);
    assert!(super::line::has_connection(&server));
    assert_eq!(fixture.tabs(cx), 1);
}
