//! The text that somebody looks for in a terminal.

use super::super::*;
use super::window::texts;
use super::{SECRET, tell};
use crate::terminal_view::Searched;

/// It is on the screen while the field is open, so nothing here prints the window then.
pub fn run(fixture: &Fixture, cx: &mut TestAppContext) {
    fixture.press("ctrl-shift-f", cx);
    fixture.find(SECRET, cx);
    assert!(fixture.value_of("find", cx) == SECRET);
    assert!(fixture.find_says(cx).as_deref() == Some(strings::NO_MATCHES));
    tell("finding", format!("{:?}", Searched::Nothing));
    fixture.press("escape", cx);
    assert!(!fixture.has("find", cx));
    texts("finding", fixture, cx);
}
