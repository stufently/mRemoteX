use super::preview::PREVIEW_LINES;
use super::*;
use crate::visible::SHORT_CHARS;

#[test]
fn preview_is_short_and_shows_hidden_characters() {
    let long = "ж".repeat(SHORT_CHARS + 1);
    let text = format!("a\tb\x1b[31m\u{202e}\n{long}\n3\n4\n5\n6");
    let preview = preview(&text);
    assert_eq!(preview.len(), PREVIEW_LINES + 1);
    assert_eq!(preview[0], "a b\u{fffd}[31m\u{fffd}");
    assert_eq!(preview[1], format!("{}…", "ж".repeat(SHORT_CHARS)));
    assert_eq!(preview[5], "…");
    assert_eq!(super::preview("one\ntwo\n"), ["one", "two"]);
}

#[test]
fn preview_shows_tag_characters() {
    for hidden in [
        '\u{ad}',
        '\u{61c}',
        '\u{feff}',
        '\u{e0000}',
        '\u{e0041}',
        '\u{e007f}',
    ] {
        let preview = preview(&format!("a{hidden}b"));
        assert_eq!(preview, ["a\u{fffd}b"], "{hidden:?}");
    }
    assert_eq!(preview("a\u{e0080}b"), ["a\u{e0080}b"]);
}

#[test]
fn a_question_warns_about_lines_that_run() {
    let large = "rm a\n".repeat(300_000);
    let question = |text: &str, runs| {
        let Question { title, warning, .. } = Question::new(text, runs);
        (title, warning)
    };
    let title = || "Paste 1.4 MB?".to_owned();
    assert_eq!(
        question(&large, false),
        (title(), strings::LARGE_PASTE_WARNING)
    );
    assert_eq!(question(&large, true), (title(), strings::PASTE_WARNING));
    let few = question("a\r\nb\rc", true);
    assert_eq!(few, ("Paste 3 lines?".into(), strings::PASTE_WARNING));
}
