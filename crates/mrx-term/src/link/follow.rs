//! Goes through a text without a space, also over the rows that it was broken into.

use alacritty_terminal::Term;
use alacritty_terminal::index::Point;

use super::joined::{Seam, above, below};
use super::written::ends_text;
use crate::selection::{after, before};

/// How far a text is followed each way, in cells. A longer address is refused anyway, and output
/// without spaces can fill the whole scrollback.
const MAX_CELLS: usize = 2 * 2048;
/// How many rows each way that a program has broken by itself.
const MAX_SEAMS: usize = 128;

/// The cells of the text that this one is in, from the first to the last, and where a program has
/// broken it. `None`: there is no end near enough.
pub(super) fn text_around<T>(term: &Term<T>, point: Point) -> Option<(Vec<Point>, Vec<Seam>)> {
    let (mut points, mut seams) = follow(term, point, before, |at| {
        above(term, at).map(|seam| (seam.end, seam))
    })?;
    points.reverse();
    points.push(point);
    let (rest, more) = follow(term, point, after, |at| {
        below(term, at).map(|seam| (seam.begin, seam))
    })?;
    points.extend(rest);
    seams.extend(more);
    Some((points, seams))
}

/// The cells after this one.
fn follow<T>(
    term: &Term<T>,
    mut point: Point,
    step: impl Fn(&Term<T>, Point) -> Option<Point>,
    over: impl Fn(Point) -> Option<(Point, Seam)>,
) -> Option<(Vec<Point>, Vec<Seam>)> {
    let (mut points, mut seams) = (Vec::new(), Vec::new());
    for _ in 0..MAX_CELLS {
        point = match step(term, point).filter(|next| !ends_text(term, *next)) {
            Some(next) => next,
            None => match over(point) {
                Some(_) if seams.len() == MAX_SEAMS => return None,
                Some((next, seam)) => {
                    seams.push(seam);
                    next
                }
                None => return Some((points, seams)),
            },
        };
        points.push(point);
    }
    None
}
