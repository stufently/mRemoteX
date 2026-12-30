//! The picture with the number that lies over the taskbar button.

/// Blue, green, red and opacity.
type Pixel = [u8; 4];

const NOTHING: Pixel = [0; 4];
const RED: Pixel = [0x1c, 0x2b, 0xc4, 0xff];
const WHITE: Pixel = [0xff; 4];

/// Each digit has five rows of three points, from the top.
const DIGITS: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b111, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b010, 0b010, 0b010],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
];

/// A square of `side` pixels in rows from the top. At least 16 pixels have room for two digits.
pub fn pixels(number: u32, side: usize) -> Vec<u8> {
    let digits: Vec<usize> = number
        .to_string()
        .bytes()
        .map(|digit| usize::from(digit - b'0'))
        .collect();
    // With a gap of one point between two digits.
    let points = digits.len() * 4 - 1;
    let scale = ((side - 2) / points).min((side - 2) / 5).max(1);
    let left = side.saturating_sub(points * scale) / 2;
    let top = side.saturating_sub(5 * scale) / 2;
    let is_white = |x: usize, y: usize| {
        let (Some(x), Some(y)) = (x.checked_sub(left), y.checked_sub(top)) else {
            return false;
        };
        let (column, row) = (x / scale, y / scale);
        let digit = digits.get(column / 4);
        column % 4 < 3
            && row < 5
            && digit.is_some_and(|d| DIGITS[*d][row] & (4 >> (column % 4)) != 0)
    };
    let pixel = |index: usize| match (index % side, index / side) {
        (x, y) if is_white(x, y) => WHITE,
        (x, y) if is_outside(x, y, side) => NOTHING,
        _ => RED,
    };
    (0..side * side).flat_map(pixel).collect()
}

/// The corners are cut.
fn is_outside(x: usize, y: usize, side: usize) -> bool {
    let from_edge = |at: usize| at.min(side - 1 - at);
    from_edge(x) + from_edge(y) < side / 8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(number: u32, side: usize) -> Vec<String> {
        let pixels = pixels(number, side);
        let rows = pixels.chunks(side * 4).map(|row| {
            let letters = row.chunks(4).map(|pixel| match pixel[3] {
                0 => ' ',
                _ if pixel == WHITE => '#',
                _ => '.',
            });
            letters.collect()
        });
        rows.collect()
    }

    #[test]
    fn a_small_button_shows_both_numbers() {
        let three = [
            "  ............  ",
            " .............. ",
            "................",
            ".....######.....",
            ".....######.....",
            ".........##.....",
            ".........##.....",
            ".....######.....",
            ".....######.....",
            ".........##.....",
            ".........##.....",
            ".....######.....",
            ".....######.....",
            "................",
            " .............. ",
            "  ............  ",
        ];
        assert_eq!(drawn(3, 16), three);
        assert_eq!(drawn(12, 16)[3], "...##....######.");
    }

    /// The pictures of the usual display scales.
    #[test]
    fn no_digit_is_cut_off() {
        for side in [16, 20, 24, 28, 32, 48] {
            for number in [3, 12, 88] {
                let rows = drawn(number, side);
                assert_eq!(rows.len(), side);
                assert!(rows.concat().contains('#'), "{number} at {side}");
                let is_free = |row: &String| !row.contains('#');
                assert!(is_free(&rows[0]) && is_free(&rows[side - 1]), "{rows:#?}");
                let has_margin = |row: &String| !row.starts_with('#') && !row.ends_with('#');
                assert!(rows.iter().all(has_margin), "{rows:#?}");
            }
        }
    }
}
