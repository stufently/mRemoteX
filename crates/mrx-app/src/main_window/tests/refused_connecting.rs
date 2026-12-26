//! A connection from the tree or a tab while the properties have a text that is not saved.

use super::line::has_connection;
use super::*;

#[gpui_kit::test]
async fn a_refused_address_connects_to_no_former_one(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (old, port) = silent_server();
    let (new, new_port) = silent_server();
    let folder = fixture.folder(None, "EU", cx);
    fixture.set(folder, cx, |own| own.port = Some(port));
    let id = fixture.here(Some(folder), "web-01", port, cx);
    fixture.double_click_row("EU", cx);
    fixture.select("web-01", cx);
    fixture.type_and_leave("prop-port", "70000", cx);
    fixture.double_click_row("web-01", cx);
    assert_eq!(fixture.tabs(cx), 0);
    assert!(fixture.notices(cx) > 0 && fixture.problems(cx) == 1);
    fixture.window(cx, |window, cx| window.clear_notifications(cx));
    // Nobody has left the field yet: first the change, then the connection.
    fixture.replace_text("prop-port", &new_port.to_string(), cx);
    fixture.update(cx, |main, window, cx| main.open_server(id, window, cx));
    assert_eq!(fixture.own(id, cx).port, Some(new_port));
    assert_eq!(fixture.tabs(cx), 1);
    assert!(has_connection(&new) && !has_connection(&old));

    // The same for a tab, and for what comes from a folder.
    fixture.event(0, SessionEvent::Failed(SshError::ConnectionLost), cx);
    fixture.set(id, cx, |own| own.port = None);
    fixture.select("EU", cx);
    fixture.type_and_leave("prop-port", "70000", cx);
    fixture.choose("connect-tab", cx);
    assert_eq!(fixture.state(0, cx), "ended");
    assert!(!has_connection(&old));
    fixture.window(cx, |window, cx| window.clear_notifications(cx));
    fixture.type_and_leave("prop-port", &new_port.to_string(), cx);
    fixture.choose("connect-tab", cx);
    assert!(has_connection(&new) && !has_connection(&old));
}

/// The properties show something else.
#[gpui_kit::test]
async fn a_refused_text_stops_no_other_server(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    fixture.server(None, "a", cx);
    fixture.select("a", cx);
    fixture.type_and_leave("prop-host", "bad host", cx);
    fixture.update(cx, |main, window, cx| main.open_server(id, window, cx));
    assert!(has_connection(&server));
}
