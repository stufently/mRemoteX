//! REP without the repeats that nobody can see.

use alacritty_terminal::Term;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Point};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Processor, Timeout};

/// Most repeats in one chunk of output for REPs longer than a line: 20 screens of
/// 120×40.
const MAX_LONG: usize = 100_000;

/// Repeats the last character `count` times, right after `done` repeats of it.
/// The visible part and the cursor end up as if every repeat was made. Only the
/// history may get fewer copies of a line filled with one character.
///
/// `spent` counts the repeats made for long REPs in one chunk of output. Above
/// the limit a long REP only moves the cursor along its line. This does change
/// the picture, but only for a server that fills the screen again and again to
/// keep the terminal busy.
pub(crate) fn repeat<L: EventListener, T: Timeout>(
    term: &mut Term<L>,
    parser: &mut Processor<T>,
    count: usize,
    done: usize,
    spent: &mut usize,
) {
    let mut rep = |term: &mut Term<L>, count: usize| {
        if count > 0 {
            parser.advance(term, format!("\x1b[{count}b").as_bytes());
        }
    };
    let columns = term.columns();

    let before = cursor(term);
    rep(term, 1);
    // A combining mark, or the end of a line that does not wrap. Marks pile up in
    // one cell, which takes memory. Up to three columns, a wide character can
    // also come back to the same place.
    if columns > 3 && cursor(term) == before {
        return;
    }

    // After this many, every line that the cursor can reach is full. Insertion
    // moves halves of old wide characters into the first screen of new lines,
    // so that one has to scroll away too.
    let screens = if term.mode().contains(TermMode::INSERT) {
        2
    } else {
        1
    };
    let fill = columns * (screens * term.screen_lines() + 1);
    let left = count - 1;
    let exact = if left < columns {
        left
    } else if *spent < MAX_LONG {
        let exact = left.min(fill.saturating_sub(done + 1));
        *spent += exact;
        exact
    } else {
        0
    };
    rep(term, exact);
    if left > exact {
        // From here on only the cursor moves, in circles of one line.
        let line = term.grid().cursor.point.line;
        let wide = term.grid()[line][Column(0)]
            .flags
            .contains(Flags::WIDE_CHAR);
        let circle = if wide { columns / 2 } else { columns };
        rep(term, (left - exact) % circle);
    }
}

fn cursor<L: EventListener>(term: &Term<L>) -> (Point, bool) {
    let cursor = &term.grid().cursor;
    (cursor.point, cursor.input_needs_wrap)
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::index::Line;
    use alacritty_terminal::term::Config;
    use alacritty_terminal::vte::ansi::StdSyncHandler;

    use super::*;
    use crate::screen::{Screen, snapshot};
    use crate::{GridSize, TerminalModel};

    fn bare(size: GridSize) -> (Term<VoidListener>, Processor<StdSyncHandler>) {
        let term = Term::new(Config::default(), &size, VoidListener);
        (term, Processor::new())
    }

    /// Several equal marks on one character become one: their number may differ.
    fn without_extra_marks(mut screen: Screen) -> Screen {
        for run in screen.lines.iter_mut().flatten() {
            while run.text.contains("\u{301}\u{301}") {
                run.text = run.text.replace("\u{301}\u{301}", "\u{301}");
            }
        }
        screen
    }

    /// Random but repeatable output with many REPs, compared to the bare parser.
    #[test]
    fn nothing_visible_changes() {
        #[rustfmt::skip]
        const PIECES: &[&str] = &[
            "\x1b[b", "\x1b[0b", "\x1b[1b", "\x1b[7b", "\x1b[40b", "\x1b[65535b", "\x1b[99999b",
            "\x1b[0061b", "\x1b[50;3b", "\x1b[50:3b", "\x1b[;50b", "\x1b[5\n0b", "\x1b[5\x7f0b", "\x1b[5я0b",
            "\x1b[?50b", "\x1b[50 b", "\x1b[50\x18b", "\x1b[\x1b[50b", "\x1b(50b",
            "a", "b", "漢", "e\u{301}", "\u{301}", "\r", "\n", "\t",
            "\x1b[H", "\x1b[2;3H", "\x1b[9;2H", "\x1b[2;3r", "\x1b[1;2r", "\x1b[r",
            "\x1b[?7l", "\x1b[?7h", "\x1b[4h", "\x1b[4l", "\x1b[31m", "\x1b[m", "\x1b[2J",
            "\x1b[?1049h", "\x1b[?1049l", "\x1b]2;5b\x07", "\x1bM",
        ];
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = move |bound: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 16) as usize % bound
        };
        for _ in 0..500 {
            let size = GridSize::new(2 + next(9) as u16, 1 + next(5) as u16);
            let mut model = TerminalModel::new(size, 20);
            let (mut term, mut parser) = bare(size);
            let mut output = String::new();
            for _ in 0..next(20) {
                output += PIECES[next(PIECES.len())];
            }
            let bytes = output.as_bytes();
            let (head, tail) = bytes.split_at(next(bytes.len() + 1));
            model.feed(head);
            model.feed(tail);
            parser.advance(&mut term, bytes);
            assert!(
                without_extra_marks(model.screen()) == without_extra_marks(snapshot(&term, size)),
                "{size:?} {output:?}"
            );
        }
    }

    #[test]
    fn combining_marks_do_not_pile_up() {
        let (mut term, mut parser) = bare(GridSize::new(80, 24));
        parser.advance(&mut term, "e\u{301}".as_bytes());
        repeat(&mut term, &mut parser, 65535, 0, &mut 0);
        let marks = term.grid()[Line(0)][Column(0)].zerowidth().unwrap();
        assert_eq!(marks.len(), 2);
    }
}
