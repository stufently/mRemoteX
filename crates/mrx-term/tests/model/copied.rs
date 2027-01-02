//! Text that the server wants on the clipboard.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use mrx_term::Copied;

use super::*;

/// The limit of the plan, in base64.
const MOST: usize = 1024 * 1024;

fn clipboard_term() -> TerminalModel {
    let offers = Offers {
        clipboard: true,
        programs: Programs::Answer,
        messages: true,
    };
    TerminalModel::new(GridSize::new(80, 24), 100, offers)
}

fn sequence(buffers: &str, text: &str) -> String {
    format!("\x1b]52;{buffers};{}\x07", STANDARD.encode(text))
}

/// The text, or "too long". It must not have a `Debug` that could show it by mistake.
fn take(t: &mut TerminalModel) -> Option<String> {
    t.take_copied().map(|copied| match copied {
        Copied::Text(text) => text,
        Copied::TooLong => "too long".into(),
    })
}

#[test]
fn only_a_whole_text_for_the_clipboard_is_taken() {
    let text = Some("скопировано\n");
    let cases = [
        ("clipboard", "52;c;{}\x07", text),
        // As tmux writes it.
        ("no name", "52;;{}\x07", text),
        ("two names", "52;pc;{}\x07", text),
        ("another end", "52;c;{}\x1b\\", text),
        ("lines, as base64 writes them", "52;c;\r\n{}\r\n\x07", text),
        ("primary selection", "52;p;{}\x07", None),
        ("select", "52;s;{}\x07", None),
        ("cut buffers", "52;01234567;{}\x07", None),
        ("a question", "52;c;?\x07", None),
        ("a question without a name", "52;;?\x1b\\", None),
        ("no text", "52;c;\x07", None),
        ("no buffers", "52;{}\x07", None),
        ("not base64", "52;c;{}*\x07", None),
        ("too much", "52;c;{};c\x07", None),
        ("a piece", "52;c;YWJj\x18", None),
        ("another piece", "52;c;YWJj\x1a", None),
        ("a new sequence", "52;c;YWJj\x1b[1m", None),
        ("a title", "2;52;c;{}\x07", None),
        ("another number", "520;c;{}\x07", None),
        ("not UTF-8", "52;c;/w==\x07", None),
    ];
    for (what, form, expected) in cases {
        let body = form.replace("{}", &STANDARD.encode("скопировано\n"));
        let output = format!("\x1b]{body}after").into_bytes();
        for split in 0..=output.len() {
            let mut t = clipboard_term();
            let mut reply = t.feed(&output[..split]);
            reply.extend(t.feed(&output[split..]));
            let taken = take(&mut t);
            assert_eq!(taken.as_deref(), expected, "{what} split at {split}");
            assert!(take(&mut t).is_none(), "{what}: once");
            assert!(reply.is_empty(), "{what}: an answer");
            assert_eq!(t.screen().line_text(0), "after", "{what}");
        }
        // A local shell.
        let mut t = term();
        assert!(t.feed(&output).is_empty(), "{what}");
        assert!(take(&mut t).is_none(), "{what}");
        assert_eq!(t.screen().line_text(0), "after", "{what}");
    }
}

#[test]
fn a_long_text_is_whole_or_not_there() {
    // Three letters are four of base64.
    let longest = "x".repeat(MOST / 4 * 3);
    let mut t = clipboard_term();
    for chunk in sequence("c", &longest).as_bytes().chunks(10_007) {
        t.feed(chunk);
    }
    assert!(take(&mut t).is_some_and(|text| text == longest));
    let mut output = sequence("c", &longest);
    output.insert(output.len() - 1, 'A');
    t.feed(output.as_bytes());
    assert_eq!(take(&mut t).as_deref(), Some("too long"));
    // Nobody wanted that one on the clipboard.
    t.feed(output.replace("52;c", "52;p").as_bytes());
    assert!(take(&mut t).is_none());
    assert_eq!(t.screen().line_text(0), "");
}

#[test]
fn the_last_text_counts() {
    let mut t = clipboard_term();
    let all: String = (0..1000).map(|n| sequence("", &format!("{n}"))).collect();
    t.feed(all.as_bytes());
    // It has no text, so it takes no place.
    t.feed(b"\x1b]52;c;?\x07");
    assert_eq!(take(&mut t).as_deref(), Some("999"));
    assert!(take(&mut t).is_none());
}
