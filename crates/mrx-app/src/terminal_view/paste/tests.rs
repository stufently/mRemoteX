use super::*;

#[test]
fn preview_is_short_and_shows_hidden_characters() {
    let long = "ж".repeat(PREVIEW_CHARS + 1);
    let text = format!("a\tb\x1b[31m\u{202e}\n{long}\n3\n4\n5\n6");
    let preview = preview(&text);
    assert_eq!(preview.len(), PREVIEW_LINES + 1);
    assert_eq!(preview[0], "a b\u{fffd}[31m\u{fffd}");
    assert_eq!(preview[1], format!("{}…", "ж".repeat(PREVIEW_CHARS)));
    assert_eq!(preview[5], "…");
    assert_eq!(super::preview("one\ntwo\n"), ["one", "two"]);
}
