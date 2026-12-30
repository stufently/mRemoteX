//! The picture with the number that lies over the taskbar button.

/// Blue, green, red and opacity.
type Pixel = [u8; 4];

const NOTHING: Pixel = [0; 4];
const RED: Pixel = [0x1c, 0x2b, 0xc4, 0xff];
const WHITE: Pixel = [0xff; 4];

/// Each character has five rows of three points, from the top.
type Glyph = [u8; 5];

const DIGITS: [Glyph; 10] = [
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
const PLUS: Glyph = [0b000, 0b010, 0b111, 0b010, 0b000];

/// Two characters have room there. None: there is no number.
pub fn text(count: usize) -> Option<String> {
    match count {
        0 => None,
        1..=9 => Some(count.to_string()),
        _ => Some("9+".to_owned()),
    }
}

/// A square of `side` pixels in rows from the top. At least 16 pixels have room for two
/// characters. `text` has digits and "+".
pub fn pixels(text: &str, side: usize) -> Vec<u8> {
    let glyphs = text.bytes().map(|letter| match letter {
        b'0'..=b'9' => DIGITS[usize::from(letter - b'0')],
        _ => PLUS,
    });
    let glyphs: Vec<Glyph> = glyphs.collect();
    // With a gap of one point between two characters.
    let points = (glyphs.len() * 4).saturating_sub(1).max(1);
    let scale = ((side - 2) / points).min((side - 2) / 5).max(1);
    let left = side.saturating_sub(points * scale) / 2;
    let top = side.saturating_sub(5 * scale) / 2;
    let is_white = |x: usize, y: usize| {
        let (Some(x), Some(y)) = (x.checked_sub(left), y.checked_sub(top)) else {
            return false;
        };
        let (column, row) = (x / scale, y / scale);
        let rows = glyphs.get(column / 4);
        let row = rows.and_then(|rows| rows.get(row));
        // The fourth column is the gap.
        row.is_some_and(|row| row & (0b100 >> (column % 4)) != 0)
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
mod tests;
