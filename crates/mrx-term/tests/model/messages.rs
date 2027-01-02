//! What programs tell the person at the terminal: OSC 9 and OSC 777.

use mrx_term::Message;

use super::*;

fn terminal(messages: bool) -> TerminalModel {
    let offers = Offers {
        messages,
        ..Offers::default()
    };
    TerminalModel::new(GridSize::new(80, 24), 100, offers)
}

/// The title and the text. The message itself has no `Debug` that could show it by mistake.
fn take(t: &mut TerminalModel) -> Option<(String, String)> {
    let Message { title, text } = t.take_message()?;
    Some((title.unwrap_or_default(), text))
}

#[test]
fn only_a_whole_message_is_taken() {
    let cases = [
        ("9;Готово\x07", Some(("", "Готово"))),
        ("9;Task finished\x1b\\", Some(("", "Task finished"))),
        ("9;3 tests; 1 failed\x07", Some(("", "3 tests; 1 failed"))),
        ("9; two\r\nlines \x07", Some(("", "two  lines"))),
        (
            "777;notify;Build;done; 3 s\x07",
            Some(("Build", "done; 3 s")),
        ),
        ("777;notify;Build\x1b\\", Some(("", "Build"))),
        ("777;notify;;done\x07", Some(("", "done"))),
        // The progress and other commands of ConEmu.
        ("9;4;1;50\x07", None),
        ("9;4\x07", None),
        ("9;12;\x1b\\", None),
        ("9;\r\n4;3\x07", None),
        // Nothing to say, and other commands.
        ("9;\x07", None),
        ("9; \x07", None),
        ("777;notify;;\x07", None),
        ("777;precmd\x07", None),
        // Cut off.
        ("9;Task\x18", None),
        ("9;Task\x1a", None),
        ("9;Task\x1b[1m", None),
        ("777;notify;Build;do\x18", None),
        // Something else, and a bell alone.
        ("99;Task\x07", None),
        ("2;9;Task\x07", None),
        ("77;notify;a;b\x07", None),
        ("2;\x07\x07", None),
    ];
    for (body, expected) in cases {
        let expected = expected.map(|(title, text)| (title.to_owned(), text.to_owned()));
        let output = format!("\x1b]{body}after").into_bytes();
        for split in 0..=output.len() {
            let mut t = terminal(true);
            let mut reply = t.feed(&output[..split]);
            reply.extend(t.feed(&output[split..]));
            assert_eq!(take(&mut t), expected, "{body:?} split at {split}");
            assert!(take(&mut t).is_none(), "{body:?}: once");
            assert!(reply.is_empty(), "{body:?}: an answer");
            assert_eq!(t.screen().line_text(0), "after", "{body:?}");
        }
        let mut t = terminal(false);
        t.feed(&output);
        assert!(take(&mut t).is_none(), "{body:?}: nobody wants it");
        assert_eq!(t.screen().line_text(0), "after", "{body:?}");
    }
}

/// The beginning says enough, and a server cannot fill the memory with it.
#[test]
fn a_long_message_is_cut() {
    let mut t = terminal(true);
    t.feed(b"\x1b]9;");
    for _ in 0..1000 {
        t.feed(&[b'x'; 1000]);
    }
    t.feed(b"\x07");
    assert_eq!(take(&mut t), Some((String::new(), "x".repeat(1024))));
}

#[test]
fn the_last_message_counts() {
    let mut t = terminal(true);
    t.feed(b"\x1b]9;one\x07\x1b]9;two\x07\x1b]9;4;3\x07");
    assert_eq!(take(&mut t), Some((String::new(), "two".to_owned())));
}
