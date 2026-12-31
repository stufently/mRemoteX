//! Where a match is on the screen.

use super::*;

/// The first rows can be under the field of the search.
#[test]
fn a_match_comes_to_the_middle() {
    let output = lines(0..50) + "needle\r\n" + &lines(0..50);
    let mut t = term(20, 11, 1000, &output);
    assert!(search(&mut t, NEEDLE, Older).is_some());
    assert_eq!(t.selected_rows(), Some((5, 5)));
    // (rows up, where it is before and after the next search)
    for (scroll, before, after) in [(-2, 3, 3), (-3, 2, 5), (5, 10, 10), (6, 11, 5)] {
        t.scroll_lines(scroll);
        let row = t.selected_rows().map(|(first, _)| first);
        assert_eq!(
            row.map(i32::from),
            Some(before).filter(|row| *row < 11),
            "{scroll}"
        );
        assert!(search(&mut t, NEEDLE, Older).is_some());
        let row = t.selected_rows().map(|(first, _)| first);
        assert_eq!(row.map(i32::from), Some(after), "{scroll}");
        t.scroll_lines(5 - after);
    }
    // Nothing is above the oldest line.
    let mut t = term(20, 11, 1000, &(NEEDLE.to_owned() + "\r\n" + &lines(0..50)));
    assert!(search(&mut t, NEEDLE, Older).is_some());
    assert_eq!(t.selected_rows(), Some((0, 0)));
}
