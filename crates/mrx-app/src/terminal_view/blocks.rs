//! Block elements (U+2580 to U+259F) as rectangles. The glyphs of a font do not fill
//! the cell, or cover the lines around it.

use gpui_kit::{Bounds, Pixels, Point, Size, point, px};

/// Left, top, right and bottom in eighths of the cell.
type Eighths = [u8; 4];

const NONE: Eighths = [0; 4];
const FULL: Eighths = [0, 0, 8, 8];
const TOP: Eighths = [0, 0, 8, 4];
const BOTTOM: Eighths = [0, 4, 8, 8];
const LEFT: Eighths = [0, 0, 4, 8];
const RIGHT: Eighths = [4, 0, 8, 8];
const TOP_LEFT: Eighths = [0, 0, 4, 4];
const TOP_RIGHT: Eighths = [4, 0, 8, 4];
const BOTTOM_LEFT: Eighths = [0, 4, 4, 8];
const BOTTOM_RIGHT: Eighths = [4, 4, 8, 8];

pub(super) fn is_block(c: char) -> bool {
    matches!(c, '\u{2580}'..='\u{259f}')
}

/// How much of the text color a block has.
pub(super) fn opacity(block: char) -> f32 {
    match block {
        '░' => 0.25,
        '▒' => 0.5,
        '▓' => 0.75,
        _ => 1.,
    }
}

/// The parts of a block. They do not overlap.
fn parts(block: char) -> [Eighths; 2] {
    let code = block as u32;
    let one = match block {
        '▀' => TOP,
        '▁'..='█' => [0, (0x2588 - code) as u8, 8, 8],
        '▉'..='▏' => [0, 0, (0x2590 - code) as u8, 8],
        '▐' => RIGHT,
        '░' | '▒' | '▓' => FULL,
        '▔' => [0, 0, 8, 1],
        '▕' => [7, 0, 8, 8],
        '▖' => BOTTOM_LEFT,
        '▗' => BOTTOM_RIGHT,
        '▘' => TOP_LEFT,
        '▝' => TOP_RIGHT,
        '▙' => return [LEFT, BOTTOM_RIGHT],
        '▚' => return [TOP_LEFT, BOTTOM_RIGHT],
        '▛' => return [TOP, BOTTOM_LEFT],
        '▜' => return [TOP, BOTTOM_RIGHT],
        '▞' => return [TOP_RIGHT, BOTTOM_LEFT],
        '▟' => return [TOP_RIGHT, BOTTOM],
        _ => NONE,
    };
    [one, NONE]
}

/// The rectangles of `cols` equal blocks from the cell `(col, row)` on. Blocks that
/// touch become one: a screen full of them stays cheap.
pub(super) fn rectangles(
    block: char,
    origin: Point<Pixels>,
    cell: Size<Pixels>,
    (col, row): (u16, u16),
    cols: u16,
) -> impl Iterator<Item = Bounds<Pixels>> {
    // Neighbors compute a common edge in the same way, so no gap is between them.
    let edge = |start, size, index: u16, eighths: u8| {
        start + size * (f32::from(index) + f32::from(eighths) / 8.)
    };
    parts(block)
        .into_iter()
        .filter(|part| *part != NONE)
        .flat_map(move |[left, top, right, bottom]| {
            let step = if left == 0 && right == 8 { cols } else { 1 };
            let top = edge(origin.y, cell.height, row, top);
            let bottom = edge(origin.y, cell.height, row, bottom);
            (0..cols).step_by(step.max(1).into()).map(move |index| {
                let first = col + index;
                let mut from = edge(origin.x, cell.width, first, left);
                let mut to = edge(origin.x, cell.width, first + step - 1, right);
                // Less than a pixel could be rounded to nothing.
                if to - from < px(1.) {
                    if left == 0 {
                        to = from + px(1.);
                    } else {
                        from = to - px(1.);
                    }
                }
                Bounds::from_corners(point(from, top), point(to, bottom))
            })
        })
}

#[cfg(test)]
mod tests {
    use gpui_kit::size;

    use super::*;

    const ORIGIN: Point<Pixels> = Point {
        x: px(3.),
        y: px(5.),
    };

    fn cell() -> Size<Pixels> {
        size(px(7.7), px(17.))
    }

    fn at(block: char, col: u16, cols: u16) -> Vec<Bounds<Pixels>> {
        rectangles(block, ORIGIN, cell(), (col, 2), cols).collect()
    }

    /// Edges in whole pixels, as they are drawn.
    fn drawn(block: char, col: u16, cols: u16) -> Vec<[i32; 4]> {
        let round = |value: Pixels| f32::from(value).round() as i32;
        let edges = |b: Bounds<Pixels>| [b.left(), b.top(), b.right(), b.bottom()].map(round);
        at(block, col, cols).into_iter().map(edges).collect()
    }

    fn pixels(parts: &[[i32; 4]]) -> Vec<(i32, i32)> {
        let mut all: Vec<_> = parts
            .iter()
            .flat_map(|&[l, t, r, b]| (t..b).flat_map(move |y| (l..r).map(move |x| (x, y))))
            .collect();
        all.sort_unstable();
        all
    }

    #[test]
    fn every_block_stays_in_its_cell() {
        for block in '\u{2580}'..='\u{259f}' {
            assert!(is_block(block));
            for col in 0..200 {
                let [left, top, right, bottom] = drawn('█', col, 1)[0];
                assert_eq!([top, bottom], [39, 56]);
                let parts = drawn(block, col, 1);
                assert!(!parts.is_empty(), "{block}");
                for [l, t, r, b] in parts {
                    assert!(left <= l && l < r && r <= right, "{block} {col}");
                    assert!(top <= t && t < b && b <= bottom, "{block} {col}");
                }
            }
        }
        assert!(!is_block('\u{257f}') && !is_block('\u{25a0}'));
    }

    #[test]
    fn opposite_blocks_fill_the_cell() {
        let pairs = ["▀▄", "▌▐", "▘▟", "▝▙", "▖▜", "▗▛", "▚▞"];
        for pair in pairs {
            for col in 0..200 {
                let both: Vec<_> = pair.chars().flat_map(|c| drawn(c, col, 1)).collect();
                // Sorted, so a pixel that is there twice would show.
                assert_eq!(pixels(&both), pixels(&drawn('█', col, 1)), "{pair} {col}");
            }
        }
    }

    #[test]
    fn eighths_grow_to_a_full_block() {
        let width = |block| at(block, 4, 1)[0].size.width / cell().width * 8.;
        let widths: Vec<_> = "▏▎▍▌▋▊▉█".chars().map(width).collect();
        let height = |block| at(block, 4, 1)[0].size.height / cell().height * 8.;
        let heights: Vec<_> = "▁▂▃▄▅▆▇█".chars().map(height).collect();
        for sizes in [widths, heights] {
            for (expected, size) in (1..).zip(sizes) {
                // The thinnest one is a little wider: a whole pixel.
                assert!((size - expected as f32).abs() < 0.05, "{expected}: {size}");
            }
        }
        assert_eq!(drawn('▔', 0, 1), [[3, 39, 11, 41]]);
        assert_eq!(drawn('▕', 0, 1), [[10, 39, 11, 56]]);
    }

    #[test]
    fn equal_blocks_are_drawn_together() {
        for block in ['█', '░', '▒', '▓', '▄', '▔'] {
            let one_by_one: Vec<_> = (3..123).flat_map(|col| drawn(block, col, 1)).collect();
            let together = drawn(block, 3, 120);
            assert_eq!(together.len(), 1, "{block}");
            // Neither gaps nor pixels that are drawn twice: a shade would show them.
            assert_eq!(pixels(&together), pixels(&one_by_one), "{block}");
        }
        assert_eq!(drawn('▌', 3, 120).len(), 120);
        assert_eq!(drawn('▛', 3, 120).len(), 121);
    }
}
