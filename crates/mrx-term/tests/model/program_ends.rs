//! What ends a program that does not say so itself: a prompt, a full reset, the alternate screen.

use mrx_agent::program::Records;

use super::programs::{take, terminal};
use super::*;

/// A full reset, RIS, also ends the string that it comes in, as it does for the parser.
#[test]
fn a_full_reset_leaves_no_agent() {
    let rows: [(&str, &[&str]); 9] = [
        ("\x1bc", &["prompt"]),
        ("\x1b]7501;a=1\x07\x1bc", &["prompt"]),
        ("\x1bc\x1b]7501;a=1\x07", &["prompt", "a=1"]),
        ("\x1b]7501;a=1\x07\x1b]7501;b=2\x1bc", &["prompt"]),
        ("\x1b]2;title\x1bc", &["prompt"]),
        // A soft reset, a character set, a letter, and an ESC that was cut off.
        ("\x1b]7501;a=1\x07\x1b[!p", &["a=1"]),
        ("\x1b]7501;a=1\x07\x1b(c", &["a=1"]),
        ("\x1b]7501;a=c\x07c\r", &["a=c"]),
        ("\x1b]7501;a=1\x07\x1b\x18c\r", &["a=1"]),
    ];
    for (output, expected) in rows {
        let output = output.as_bytes();
        for split in 0..=output.len() {
            let mut t = terminal(Programs::Answer);
            t.feed(&output[..split]);
            t.feed(&output[split..]);
            let what = String::from_utf8_lossy(output);
            assert_eq!(take(&mut t), expected, "{what:?} split at {split}");
        }
        for programs in [Programs::Drop, Programs::Ignore] {
            let mut t = terminal(programs);
            t.feed(output);
            assert!(take(&mut t).is_empty(), "{programs:?}");
        }
    }
}

#[test]
fn the_end_of_the_alternate_screen_comes_in_its_turn() {
    let rows: [(&str, &[&str]); 9] = [
        (
            "\x1b[?1049h\x1b]7501;a=1\x07\x1b[?1049l",
            &["a=1", "screen left"],
        ),
        // An editor: what the program says after it is newer.
        (
            "\x1b[?1049h\x1b]7501;a=1\x07\x1b[?1049l\x1b]7501;b=2\x07",
            &["a=1", "screen left", "b=2"],
        ),
        (
            "\x1b[?1049h\x1b]7501;a=1\x07\x1b[?25;1049l",
            &["a=1", "screen left"],
        ),
        ("\x1b[?1049h\x1b]7501;a=1\x07\x1b[?2004l", &["a=1"]),
        // An editor before it has left the screen already, and the program says so once more.
        ("\x1b]7501;a=1\x07\x1b[?1049l", &["a=1", "screen left"]),
        (
            "\x1b]7501;a=1\x07\x1b[?1049l\x1b[?1049l",
            &["a=1", "screen left"],
        ),
        ("\x1b]7501;a=1\x07\x1b[1049l\x1b[?10491l", &["a=1"]),
        ("\x1b]7501;a=1\x07\x1b[?1049\x18l", &["a=1"]),
        ("\x1b]7501;a=1\x07\x1b[?1049h", &["a=1"]),
    ];
    for (output, expected) in rows {
        let output = output.as_bytes();
        for split in 0..=output.len() {
            let mut t = terminal(Programs::Answer);
            t.feed(&output[..split]);
            t.feed(&output[split..]);
            let what = String::from_utf8_lossy(output);
            assert_eq!(take(&mut t), expected, "{what:?} split at {split}");
        }
    }
}

/// The agent was killed and could not say that it is gone.
#[test]
fn a_prompt_ends_the_agent() {
    let mut t = terminal(Programs::Answer);
    let mut records = Records::default();
    for (output, is_there) in [
        ("\x1b]7501;state=done:app=codex\x07", true),
        ("Killed\r\n\x1b]133;A\x07$ ", false),
        ("\x1b]7501;state=idle:app=codex\x07", true),
        ("\x1bc", false),
        ("\x1b]7501;state=idle:app=codex\x07", true),
        ("\x1b]7501;state=working:app=codex\x07\x1b]133;A\x07", false),
    ] {
        t.feed(output.as_bytes());
        for event in t.take_programs() {
            records.apply(event);
        }
        assert_eq!(records.raw().is_some(), is_there, "{output:?}");
    }
}
