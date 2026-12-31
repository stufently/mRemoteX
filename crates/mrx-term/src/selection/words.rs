//! Words, for double clicks.

use alacritty_terminal::Term;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Point};
use alacritty_terminal::term::cell::Flags;

use crate::screen::shows_space;

/// How far a word is followed each way, in rows. Output without spaces can fill the whole
/// scrollback, and the search runs again whenever the pointer is over another cell.
const MAX_ROWS: usize = 100;

/// Cells that only make place for a wide character have a space.
const EMPTY: Flags = Flags::WIDE_CHAR_SPACER.union(Flags::LEADING_WIDE_CHAR_SPACER);

/// First and last cell. A character that separates words is alone, and so is a cell that is
/// drawn as a space. A colon separates too, but not in a link.
pub(super) fn word_at<T>(term: &Term<T>, mut point: Point) -> (Point, Point) {
    let grid = term.grid();
    if grid[point].flags.contains(Flags::WIDE_CHAR_SPACER) && !is_drawn_empty(term, point) {
        point.column = Column(point.column.saturating_sub(1));
    }
    if is_drawn_empty(term, point) {
        return (point, point);
    }
    let separates = |c| term.semantic_escape_chars().contains(c);
    let c = grid[point].c;
    if separates(c) && c != ':' {
        return (point, point);
    }
    let ends_link = |c| separates(c) && c != ':';
    let cells = (
        follow(term, point, before, ends_link),
        follow(term, point, after, ends_link),
    );
    if let Some(link) = link_at(term, cells, point) {
        return link;
    }
    if c == ':' {
        return (point, point);
    }
    (
        follow(term, point, before, separates),
        follow(term, point, after, separates),
    )
}

/// The link that `point` is in: from its scheme to the end of these cells, without
/// colons at the end.
fn link_at<T>(
    term: &Term<T>,
    (start, end): (Point, Point),
    point: Point,
) -> Option<(Point, Point)> {
    // Where a scheme may have begun, and how much of "://" has come after it.
    let (mut scheme, mut slashes) = (None, 0);
    let mut last = start;
    let mut next = Some(start);
    while let Some(at) = next.filter(|at| *at <= end) {
        next = after(term, at);
        let cell = &term.grid()[at];
        if cell.flags.intersects(EMPTY) {
            continue;
        }
        if cell.c != ':' {
            last = at;
        }
        match (slashes, cell.c) {
            // The rest of these cells is the link.
            (3, _) => {}
            (0, ':') if scheme.is_some() => slashes = 1,
            (1 | 2, '/') => slashes += 1,
            (_, c) => {
                let goes_on = slashes == 0 && scheme.is_some();
                slashes = 0;
                if !goes_on || !(c.is_ascii_alphanumeric() || "+-.".contains(c)) {
                    scheme = c.is_ascii_alphabetic().then_some(at);
                }
            }
        }
    }
    let scheme = scheme.filter(|_| slashes == 3)?;
    (scheme..=last).contains(&point).then_some((scheme, last))
}

fn is_drawn_empty<T>(term: &Term<T>, point: Point) -> bool {
    shows_space(&term.grid()[point.line][..], point.column.0)
}

/// The last cell in the direction of `step` before a character that `ends` the word.
fn follow<T>(
    term: &Term<T>,
    point: Point,
    step: impl Fn(&Term<T>, Point) -> Option<Point>,
    ends: impl Fn(char) -> bool,
) -> Point {
    let (mut end, mut next) = (point, point);
    for _ in 0..MAX_ROWS * term.columns() {
        let Some(point) = step(term, next) else {
            break;
        };
        next = point;
        if is_drawn_empty(term, point) {
            break;
        }
        let cell = &term.grid()[point];
        if cell.flags.intersects(EMPTY) {
            continue;
        }
        if ends(cell.c) {
            break;
        }
        end = point;
    }
    end
}

/// The cell before this one in the same line, which may have several rows.
pub(crate) fn before<T>(term: &Term<T>, mut point: Point) -> Option<Point> {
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

pub(crate) fn after<T>(term: &Term<T>, mut point: Point) -> Option<Point> {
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
