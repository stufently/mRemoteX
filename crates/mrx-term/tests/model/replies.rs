//! Answers to the queries of programs.

use super::*;

#[test]
fn device_attributes_are_answered() {
    assert!(term().feed(b"\x1b[c").starts_with(b"\x1b[?"));
}

#[test]
fn background_query_is_answered() {
    assert!(term().feed(b"\x1b]11;?\x07").starts_with(b"\x1b]11;rgb:"));
}

#[test]
fn replies_keep_their_order_and_use_changed_colors() {
    let mut t = term();
    assert_eq!(
        t.feed(b"\x1b]11;#010203\x07\x1b[5n\x1b]11;?\x07\x1b[6n"),
        b"\x1b[0n\x1b]11;rgb:0101/0202/0303\x07\x1b[1;1R"
    );
    assert!(t.feed(b"text").is_empty());
}

#[test]
fn every_color_query_is_answered() {
    let mut t = term();
    for index in 0..=255 {
        let reply = t.feed(format!("\x1b]4;{index};?\x07").as_bytes());
        assert!(reply.starts_with(format!("\x1b]4;{index};rgb:").as_bytes()));
    }
    for code in 10..=12 {
        let reply = t.feed(format!("\x1b]{code};?\x07").as_bytes());
        assert!(reply.starts_with(format!("\x1b]{code};rgb:").as_bytes()));
    }
}

#[test]
fn replies_to_one_chunk_are_bounded() {
    let mut t = term();
    let replies = t.feed(&b"\x1b[c".repeat(100_000));
    assert!(replies.len() <= 64 * 1024, "{} bytes", replies.len());
    // Only whole replies are dropped, and the next chunk is answered again.
    assert_eq!(replies.len() % b"\x1b[?6c".len(), 0);
    assert_eq!(t.feed(b"\x1b[c"), b"\x1b[?6c");
}
