//! The sequence that makes a link. The parser of the library would take a broken one for a whole one.

use super::*;

/// The start of a link that a bad sequence must not go on with.
const BEFORE: &str = "\x1b]8;;https://before.example/\x07a";

/// The address of the letter after this sequence.
fn after(sequence: &[u8]) -> Option<String> {
    let mut t = term(80, 2, BEFORE);
    t.feed(sequence);
    t.feed(b"b");
    assert_eq!(t.screen().line_text(0), "ab", "nothing else is printed");
    assert_eq!(address_at(&t, 0, 0).unwrap(), "https://before.example/");
    address_at(&t, 0, 1)
}

fn whole(parameters: &str, address: &str) -> Option<String> {
    let found = after(format!("\x1b]8;{parameters};{address}\x07").as_bytes());
    let other = after(format!("\x1b]8;{parameters};{address}{ST}").as_bytes());
    assert_eq!(found, other);
    found
}

#[test]
fn an_address_with_many_parts_is_whole_or_no_link() {
    let address = |parts: usize| format!("https://example.com/{}", ";a".repeat(parts));
    assert_eq!(whole("", &address(12)), Some(address(12)));
    assert_eq!(whole("", &address(13)), None);
    assert_eq!(whole("", &address(30)), None);
}

#[test]
fn a_sequence_above_the_limit_is_no_link() {
    // "8;" and the ";" after the parameters.
    let id = |len: usize| format!("id={}", "i".repeat(len - "id=".len()));
    let address = "https://example.com/";
    let left = 4096 - 3 - address.len();
    assert_eq!(whole(&id(left), address).as_deref(), Some(address));
    assert_eq!(whole(&id(left + 1), address), None);
    assert_eq!(whole(&id(100_000), address), None);
    let long = |len: usize| format!("{address}{}", "a".repeat(len - address.len()));
    assert_eq!(whole("", &long(2048)), Some(long(2048)));
    // The library would cut it.
    assert_eq!(whole("", &long(5000)), None);
}

#[test]
fn a_broken_sequence_ends_the_link_before_it() {
    for sequence in [
        // The library leaves these out: the host would be another one.
        &b"\x1b]8;;https://exa\x01mple.com/\x07"[..],
        b"\x1b]8;;https://example\n.com/\x07",
        b"\x1b]8;;https://example.com/\x7f\x07",
        b"\x1b]8;;https://example.com/\xc2\x9b\x07",
        b"\x1b]8;id=\x01;https://example.com/\x07",
        b"\x1b]8;;https://example.com/\xff\x07",
        b"\x1b]8;id=\xff;https://example.com/\x07",
        b"\x1b]8;https://example.com/\x07",
        // Cut off.
        b"\x1b]8;;https://example.com/\x18",
        b"\x1b]8;;https://example.com/\x1a",
        b"\x1b]8;;https://example.com/\x1b[m",
        b"\x1b]8;;https://example.com/\x1b\x1b\\",
        // The library does not see the first byte.
        b"\x1b]\x018;;https://exa\x01mple.com/\x07",
        b"\x1b]8\x01;;https://exa\x01mple.com/\x07",
        b"\x1b]8;;\x07",
    ] {
        assert_eq!(after(sequence), None, "{}", sequence.escape_ascii());
    }
}

/// A server decides how its output is cut.
#[test]
fn a_sequence_can_come_in_parts() {
    for (sequence, address) in [
        (
            "\x1b]8;id=1;https://example.com/Щ\x07",
            Some("https://example.com/%D0%A9"),
        ),
        (
            "\x1b]8;id=1;https://example.com/Щ\x1b\\",
            Some("https://example.com/%D0%A9"),
        ),
        ("\x1b]8;;https://exa\x01mple.com/\x1b\\", None),
        ("\x1b]8;;https://example.com/\x1b[1m", None),
        ("\x1b]8;;https://example.com/\x18", None),
    ] {
        let bytes = sequence.as_bytes();
        for cut in 0..=bytes.len() {
            let mut t = term(80, 2, BEFORE);
            for part in [&bytes[..cut], &bytes[cut..], b"b"] {
                t.feed(part);
            }
            assert_eq!(t.screen().line_text(0), "ab", "{sequence:?} {cut}");
            assert_eq!(
                address_at(&t, 0, 1).as_deref(),
                address,
                "{sequence:?} {cut}"
            );
        }
    }
}
