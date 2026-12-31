//! What happens to the terminal while somebody searches it.

use std::cell::Cell;

use super::*;

/// The scrollback is full: each new line moves all others, and their number stays the same.
#[test]
fn output_does_not_move_a_match_to_another_line() {
    for direction in [Older, Newer] {
        let output = lines(0..1000) + "one needle\r\n" + &lines(0..1000) + "two needle\r\n";
        let mut t = term(20, 10, 2500, &(lines(0..1000) + &output + &lines(0..500)));
        assert_eq!(t.history_len(), 2500);
        for _ in 0..4 {
            assert!(search_while(&mut t, NEEDLE, direction, "more\r\nand more\r\n").is_some());
            assert_eq!(t.selected_text().as_deref(), Some(NEEDLE));
            t.feed(lines(0..7).as_bytes());
            assert_eq!(t.selected_text().as_deref(), Some(NEEDLE));
        }
    }
}

/// The part of the lines that was searched already must not grow over others.
#[test]
fn output_does_not_hide_a_match() {
    let output = lines(0..1030) + "needle\r\n" + &lines(0..1478);
    let mut t = term(20, 10, 2500, &output);
    assert_eq!(t.history_len(), 2500);
    let wrapped = search_while(&mut t, NEEDLE, Newer, &lines(0..50));
    assert_eq!(wrapped, Some(true));
}

#[test]
fn an_unwanted_search_changes_nothing() {
    let mut t = term(20, 5, 100, &(NEEDLE.to_owned() + "\r\n" + &lines(0..50)));
    t.select(0, 1, false, SelectionKind::Words);
    let before = (t.selected_text(), t.scrolled_lines());
    assert!(before.0.is_some());
    // The person can also stop it while it looks.
    for answers in [0, 1] {
        let left: Cell<u32> = Cell::new(answers);
        let wanted = || left.replace(left.get().saturating_sub(1)) > 0;
        let mut query = Query::new(NEEDLE).unwrap();
        let step = t.search_step(&mut query, Progress::new(Older), &wanted);
        assert!(matches!(step, Step::Unwanted), "{answers}");
        assert_eq!((t.selected_text(), t.scrolled_lines()), before);
    }
    assert_eq!(search(&mut t, NEEDLE, Older), Some(false));
    assert!(t.scrolled_lines() > 0);
}

/// After too many interruptions the rest is one part, and that can be long.
#[test]
fn the_long_last_part_can_be_stopped_too() {
    let mut t = term(20, 10, 5000, &lines(0..5000));
    let mut query = Query::new(NEEDLE).unwrap();
    let mut progress = Progress::new(Older);
    let asked: Cell<u32> = Cell::default();
    loop {
        asked.set(0);
        let wanted = || asked.replace(asked.get() + 1) < 2;
        match t.search_step(&mut query, progress, &wanted) {
            Step::More(next) => progress = next,
            Step::Unwanted => return,
            _ => panic!("nobody has asked"),
        }
        t.feed(b"more\r\n");
    }
}
