//! The palette.

use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor};

/// Text color when the server sets none.
pub const DEFAULT_FG: Rgb = Rgb(0xd4, 0xd4, 0xd4);
/// Background of the terminal. Cells that no `Run` covers have this color.
pub const DEFAULT_BG: Rgb = Rgb(0x1e, 0x1e, 0x1e);

const ANSI_COLORS: [Rgb; 16] = [
    Rgb(0x2b, 0x2b, 0x2b),
    Rgb(0xd1, 0x4d, 0x4d),
    Rgb(0x4e, 0xa8, 0x5a),
    Rgb(0xc9, 0xa2, 0x3a),
    Rgb(0x4a, 0x86, 0xd8),
    Rgb(0xb0, 0x68, 0xc4),
    Rgb(0x3a, 0xa9, 0xb5),
    Rgb(0xcc, 0xcc, 0xcc),
    Rgb(0x7a, 0x7a, 0x7a),
    Rgb(0xf0, 0x71, 0x71),
    Rgb(0x73, 0xd0, 0x80),
    Rgb(0xec, 0xcb, 0x6a),
    Rgb(0x7a, 0xae, 0xf5),
    Rgb(0xd4, 0x90, 0xe6),
    Rgb(0x66, 0xcf, 0xda),
    Rgb(0xf5, 0xf5, 0xf5),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub(super) fn dimmed(self) -> Self {
        let dim = |channel: u8| (u16::from(channel) * 2 / 3) as u8;
        Self(dim(self.0), dim(self.1), dim(self.2))
    }
}

pub(super) fn resolve(color: Color, colors: &Colors) -> Rgb {
    match color {
        Color::Spec(rgb) => Rgb(rgb.r, rgb.g, rgb.b),
        Color::Indexed(index) => indexed_color(colors, usize::from(index)),
        Color::Named(name) => indexed_color(colors, name as usize),
    }
}

/// Color by its number in `Colors`: the one set by the server, or our palette.
pub(crate) fn indexed_color(colors: &Colors, index: usize) -> Rgb {
    const DIM_BLACK: usize = NamedColor::DimBlack as usize;
    const DIM_WHITE: usize = NamedColor::DimWhite as usize;
    const BACKGROUND: usize = NamedColor::Background as usize;
    const DIM_FOREGROUND: usize = NamedColor::DimForeground as usize;

    if index < alacritty_terminal::term::color::COUNT
        && let Some(rgb) = colors[index]
    {
        return Rgb(rgb.r, rgb.g, rgb.b);
    }
    match index {
        0..16 => ANSI_COLORS[index],
        16..232 => {
            let level = |step: usize| if step == 0 { 0 } else { (55 + step * 40) as u8 };
            let index = index - 16;
            Rgb(level(index / 36), level(index / 6 % 6), level(index % 6))
        }
        232..=255 => {
            let gray = (8 + (index - 232) * 10) as u8;
            Rgb(gray, gray, gray)
        }
        BACKGROUND => DEFAULT_BG,
        DIM_BLACK..=DIM_WHITE => indexed_color(colors, index - DIM_BLACK).dimmed(),
        DIM_FOREGROUND => DEFAULT_FG.dimmed(),
        // Foreground, bright foreground and cursor.
        _ => DEFAULT_FG,
    }
}
