//! Font and cell size.

use std::sync::OnceLock;

use gpui_kit::{
    Font, FontFallbacks, FontFeatures, Pixels, Size, TextRun, TextSystem, Window, WindowTextSystem,
    font, px, size,
};
use mrx_term::DEFAULT_FG;

use super::color;

/// The second one is a part of every Windows; the first one is not.
const FONTS: [&str; 2] = ["Cascadia Mono", "Consolas"];
pub(super) const FONT_SIZE: Pixels = px(14.);

/// Font and cell size.
#[derive(Clone)]
pub(in crate::terminal_view) struct Metrics {
    pub(super) font: Font,
    pub cell: Size<Pixels>,
}

impl Metrics {
    pub fn of(window: &Window) -> Self {
        let text_system = window.text_system();
        Self::new(font_family(text_system), text_system, window.scale_factor())
    }

    pub fn new(family: &'static str, text_system: &WindowTextSystem, scale: f32) -> Self {
        let mut font = font(family);
        font.features = FontFeatures::disable_ligatures();
        font.fallbacks = Some(FontFallbacks::from_fonts(vec![FONTS[1].into()]));

        // `ch_width` is the width of the glyph without the space around it.
        let id = text_system.resolve_font(&font);
        let width = text_system.ch_advance(id, FONT_SIZE).unwrap_or_default();
        // The sign of the descent in the font metrics depends on the platform. The
        // metrics of a line are the ones that drawing uses.
        let line =
            text_system.shape_line("0".into(), FONT_SIZE, &[text_run(1, font.clone())], None);
        let height = line.ascent + line.descent;
        Self {
            font,
            cell: size(
                width,
                // Whole device pixels: all lines look the same.
                px((f32::from(height) * scale).ceil() / scale),
            ),
        }
    }
}

pub(super) fn text_run(len: usize, font: Font) -> TextRun {
    TextRun {
        len,
        font,
        color: color(DEFAULT_FG),
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

/// GPUI replaces a missing family with a proportional font, so this looks at the
/// installed ones.
pub(in crate::terminal_view) fn font_family(text_system: &TextSystem) -> &'static str {
    static FAMILY: OnceLock<&str> = OnceLock::new();
    FAMILY.get_or_init(|| installed_family(text_system))
}

pub(super) fn installed_family(text_system: &TextSystem) -> &'static str {
    let installed = text_system.all_font_names();
    let found = FONTS
        .iter()
        .find(|name| installed.iter().any(|i| i == *name));
    found.unwrap_or(&FONTS[1])
}
