//! Which rows surely make one address. A wrong one would send a line of the output, such as a
//! password, to somebody else's server, so a question too many is better.

use alacritty_terminal::index::Point;

use super::joined::Seam;

/// The longest word, such as the first one of the next sentence, that may follow by chance.
const WORD: usize = 14;

/// Whether each row surely goes on with the one before. No program breaks an address that has place
/// in one row, and the host must be in the first one: a wrong one would be the address of somebody else.
/// Then the lower row must be styled as the link, have the next part of its query, or belong to an
/// address of three rows and more. `path`: where the host has ended.
pub(super) fn belong_together(
    letters: &[(char, Point)],
    path: Option<Point>,
    points: &[Point],
    seams: &[Seam],
) -> bool {
    let (first, last) = (points[0], points[points.len() - 1]);
    let inside = |seam: &&Seam| first < seam.begin && seam.begin <= last;
    let count = seams.iter().filter(inside).count();
    let first_seam = seams.iter().filter(inside).map(|seam| seam.begin).min();
    let query = letters.iter().find(|(c, _)| *c == '?').map(|(_, at)| *at);
    seams.iter().filter(inside).all(|seam| {
        let is_before = |at: Option<Point>| at.is_some_and(|at| at < seam.begin);
        // The row before has nothing but a part of the address.
        let is_later = Some(seam.begin) != first_seam;
        let has_proof = seam.is_styled
            || is_later
            || count > 1 && seam.word.iter().any(|c| "/?&=%".contains(*c));
        is_before(path)
            && points.len() > seam.width
            && !may_end(seam.last)
            && !is_plain(&seam.word)
            && !has_scheme(&seam.word)
            && (is_before(query) && has_parameter(&seam.word)
                || has_proof && !is_setting(&seam.word))
    })
}

/// The end of a sentence or of a quotation.
fn may_end(last: char) -> bool {
    ".,:;!'*)]}".contains(last)
}

/// A short word or number, as in any sentence.
pub(super) fn is_plain(word: &[char]) -> bool {
    let all = |is: fn(char) -> bool| word.iter().all(|c| is(*c) || "-'.,;:!?()\"".contains(*c));
    word.len() <= WORD && (all(char::is_alphabetic) || all(|c| c.is_ascii_digit()))
}

fn has_scheme(word: &[char]) -> bool {
    word.windows(3).any(|part| part == [':', '/', '/'])
}

/// A line of its own, as in `TOKEN=abc` or `password:abc`.
fn is_setting(word: &[char]) -> bool {
    let in_name = |c: &char| c.is_alphanumeric() || "_-.".contains(*c);
    let end = word.iter().position(|c| !in_name(c));
    end.is_some_and(|at| at > 0 && matches!(word[at], '=' | ':'))
}

/// The next part of a query, as in `b&c=d`.
fn has_parameter(word: &[char]) -> bool {
    word.split(|c| *c == '&')
        .skip(1)
        .any(|part| is_setting(part) && part.contains(&'='))
}
