//! Long texts without a space.

use std::time::{Duration, Instant};

use super::*;

/// An address that is too long is not cut to one that is not.
#[test]
fn nothing_of_a_long_link_is_opened() {
    let mut t = TerminalModel::new(GridSize::new(80, 24), 10_000, Offers::default());
    let long = format!(
        "https://example.com/{}",
        "x/https://a.example/".repeat(5_000)
    );
    t.feed(long.as_bytes());
    for scrolled in [0, 600, 10_000] {
        t.scroll_lines(scrolled);
        for col in 0..80 {
            assert_eq!(address_at(&t, 0, col), None);
        }
    }
    // Also in a narrow window, where few letters are in many rows.
    let t = term(2, 300, &format!("https://example.com/{}", "x".repeat(500)));
    assert_eq!(address_at(&t, 0, 0).unwrap().len(), 520);
}

/// The window waits for each search, and the server chooses the text.
#[test]
fn many_brackets_do_not_hold_the_window_up() {
    let mut t = TerminalModel::new(GridSize::new(80, 24), 10_000, Offers::default());
    t.feed(format!("https://example.com/{}", ")".repeat(7_000)).as_bytes());
    t.scroll_lines(20);
    let start = Instant::now();
    for col in 0..80 {
        assert_eq!(address_at(&t, 0, col), None);
    }
    // It is well under a second here. With a count for each bracket it is far more.
    assert!(start.elapsed() < Duration::from_secs(10));
}
