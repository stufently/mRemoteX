//! Words, for double clicks.

use alacritty_terminal::Term;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Point};
use alacritty_terminal::term::cell::Flags;

/// How far a word is followed each way, in rows. Output without spaces can fill the whole
/// scrollback, and the search runs again whenever the pointer is over another cell.
const MAX_ROWS: usize = 100;

/// First and last cell. A character that separates words is alone.
pub(super) fn word_at<T>(term: &Term<T>, mut point: Point) -> (Point, Point) {
    let grid = term.grid();
    if grid[point].flags.contains(Flags::WIDE_CHAR_SPACER) {
        point.column = Column(point.column.saturating_sub(1));
    }
    if term.semantic_escape_chars().contains(grid[point].c) {
        return (point, point);
    }
    (follow(term, point, before), follow(term, point, after))
}

/// The last cell of the word in the direction of `step`.
fn follow<T>(
    term: &Term<T>,
    point: Point,
    step: impl Fn(&Term<T>, Point) -> Option<Point>,
) -> Point {
    let empty = Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER;
    let (mut end, mut next) = (point, point);
    for _ in 0..MAX_ROWS * term.columns() {
        let Some(point) = step(term, next) else {
            break;
        };
        next = point;
        let cell = &term.grid()[point];
        // The cells that only make place for a wide character have a space.
        if cell.flags.intersects(empty) {
            continue;
        }
        if term.semantic_escape_chars().contains(cell.c) {
            break;
        }
        end = point;
    }
    end
}

/// The cell before this one in the same line, which may have several rows.
fn before<T>(term: &Term<T>, mut point: Point) -> Option<Point> {
    if point.column > 0 {
        point.column -= 1;
        return Some(point);
    }
    if point.line <= term.topmost_line() {
        return None;
    }
    let last = Point::new(point.line - 1i32, term.last_column());
    wraps(term, last).then_some(last)
}

fn after<T>(term: &Term<T>, mut point: Point) -> Option<Point> {
    if point.column < term.last_column() {
        point.column += 1;
        return Some(point);
    }
    let next = Point::new(point.line + 1i32, Column(0));
    (wraps(term, point) && next.line <= term.bottommost_line()).then_some(next)
}

fn wraps<T>(term: &Term<T>, last: Point) -> bool {
    term.grid()[last].flags.contains(Flags::WRAPLINE)
}
