//! What the program in the terminal asks of the input.

use alacritty_terminal::term::TermMode;

use super::TerminalModel;
use crate::mouse::MouseMode;

/// Terminal modes that change how input is encoded.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct InputMode {
    pub app_cursor: bool,
    pub bracketed_paste: bool,
    pub mouse: MouseMode,
    /// How mouse events are encoded. Without both, as the first terminals did it.
    pub sgr_mouse: bool,
    pub utf8_mouse: bool,
    /// The wheel moves the cursor: the alternate screen has nothing to scroll.
    pub alternate_scroll: bool,
}

impl TerminalModel {
    /// Whether the program draws on the screen that has no scrollback.
    pub fn is_alternate(&self) -> bool {
        self.term.mode().contains(TermMode::ALT_SCREEN)
    }

    pub fn input_mode(&self) -> InputMode {
        let mode = self.term.mode();
        InputMode {
            app_cursor: mode.contains(TermMode::APP_CURSOR),
            bracketed_paste: mode.contains(TermMode::BRACKETED_PASTE),
            mouse: if mode.contains(TermMode::MOUSE_MOTION) {
                MouseMode::Motion
            } else if mode.contains(TermMode::MOUSE_DRAG) {
                MouseMode::Drag
            } else if mode.contains(TermMode::MOUSE_REPORT_CLICK) {
                MouseMode::Click
            } else {
                MouseMode::Off
            },
            sgr_mouse: mode.contains(TermMode::SGR_MOUSE),
            utf8_mouse: mode.contains(TermMode::UTF8_MOUSE),
            alternate_scroll: mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL),
        }
    }
}
