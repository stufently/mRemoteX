//! Names of sessions and windows, which anybody can choose.

use super::poll::{answer, found, only, pane, pane_in};
use super::{N, OTHER};

#[test]
fn a_name_cannot_look_like_something_else() {
    let forged = pane("x").replace(N, OTHER);
    for name in [
        "a\tb",
        "a\nb",
        "MRX",
        ">",
        ">\nEND\n",
        "",
        "\u{202e}\u{1b}[2J☃",
        &forged,
    ] {
        let expected: String = name.chars().take(256).collect();
        assert_eq!(only(found(&answer(&pane(name), ""), "")).name, expected);
        // Nor can the name of a window.
        let session = only(found(&answer(&pane_in("0", "x", name), ""), ""));
        assert_eq!(session.panes[0].place.name, expected);
    }
    // Not UTF-8, also right before the mark.
    let stdout = answer(&pane("aXbY"), "");
    let broken = |byte: &u8| match byte {
        b'Y' => 0xf0,
        b'b' => 0xff,
        other => *other,
    };
    let stdout: Vec<u8> = stdout.iter().map(broken).collect();
    assert_eq!(only(found(&stdout, "")).name, "aX\u{fffd}\u{fffd}");
}

#[test]
fn a_long_name_is_cut() {
    let session = only(found(&answer(&pane(&"щ".repeat(10_000)), ""), ""));
    assert_eq!(session.name, "щ".repeat(256));
}

#[test]
fn debug_shows_no_name() {
    let found = found(&answer(&pane_in("0", "hunter2", "hunter2"), ""), "");
    let text = format!(
        "{found:?} {:?} {:?}",
        found.sessions, found.sessions[0].panes
    );
    assert!(!text.contains("hunter2"), "{text}");
}
