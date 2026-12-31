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

/// The library moves a selection with its lines, but does not look at what is in them.
#[test]
fn a_match_goes_with_its_text() {
    // (columns, output, what the program does, whether the match is still there)
    for (cols, output, change, is_there) in [
        (20, "a needle b", "\ra thread b", false),
        (20, "a needle b", "\ra nee", true),
        (20, "a needle b", "\rb", true),
        (20, "a needle b", "\x1b[2K", false),
        (20, "a needle b", "\r\nmore\r\n\n\n\n\n", true),
        // Over the end of a row.
        (5, "a needle b", "\x1b[1A\rx", true),
        (5, "a needle b", "\rx", false),
    ] {
        for (direction, is_kept) in [(Older, false), (Newer, false), (Older, true)] {
            let mut t = term(cols, 5, 100, output);
            assert!(search(&mut t, NEEDLE, direction).is_some());
            if is_kept {
                t.keep_match();
            }
            t.feed(change.as_bytes());
            let expected = is_there.then_some(NEEDLE);
            assert_eq!(t.selected_text().as_deref(), expected, "{change:?}");
            let runs = t.screen().lines.into_iter().flatten();
            let is_drawn = runs.into_iter().any(|run| run.style.selected);
            assert!(is_there || !is_drawn, "{change:?}");
        }
    }
    // What a person has selected is only a place.
    let mut t = term(20, 5, 100, "a needle b");
    t.select(3, 0, false, SelectionKind::Words);
    t.feed(b"\ra thread b");
    assert_eq!(t.selected_text().as_deref(), Some("thread"));
}

/// The text that has come to its place is nobody's choice.
#[test]
fn a_match_that_has_gone_is_forgotten() {
    let mut t = term(20, 5, 100, "ab 0\r\nneedle\r\nab 2");
    assert!(search(&mut t, NEEDLE, Older).is_some());
    t.keep_match();
    t.feed(b"\x1b[2;1Hthread");
    assert_eq!(search(&mut t, "ab", Older), Some(false));
    assert_eq!(t.selected_rows(), Some((2, 2)), "from the lower end");
    // Another text, and there is none.
    t.forget_match();
    assert_eq!(t.selected_text(), None);
}
