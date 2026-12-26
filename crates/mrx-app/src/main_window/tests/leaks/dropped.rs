//! A password that the program does not take, and says so.

use mrx_core::SecretKind;

use super::super::*;
use super::SECRET;
use super::window::texts;

pub fn run(fixture: &Fixture, cx: &mut TestAppContext) {
    let id = fixture.server(None, "web-03", cx);
    fixture.select("web-03", cx);
    fixture.type_and_leave("prop-host", "bad host", cx);
    fixture.click("prop-password-saved", cx);
    fixture.type_into("prop-password", SECRET, cx);
    fixture.press("enter", cx);
    assert!(fixture.notices(cx) > 0);
    texts("dropped", fixture, cx);
    let saved = fixture.saved_secret(id, SecretKind::Password, cx);
    assert!(saved.is_none());
    fixture.type_and_leave("prop-host", "web-03.example", cx);

    fixture.type_into("address", "admin@web-04", cx);
    // The notices lie over the button.
    fixture.press("enter", cx);
    fixture.type_into("quick-secret", SECRET, cx);
    fixture.type_into("quick-key", "keys/a", cx);
    let shown = texts("dropped", fixture, cx);
    assert!(shown.contains(strings::PASSWORD_CLEARED));
    fixture.press("escape", cx);
    fixture.window(cx, |window, cx| window.clear_notifications(cx));
}
