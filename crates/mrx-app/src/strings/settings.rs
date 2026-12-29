//! The dialog of the settings.

use std::fmt::Display;
use std::ops::RangeInclusive;

use mrx_store::{DoubleClick, ThemeChoice};

pub const SETTINGS: &str = "Settings";
pub const OPEN_SETTINGS: &str = "Settings…";
pub const THEME: &str = "Theme";
pub const TERMINAL_IS_DARK: &str = "The terminal is dark in both themes.";
pub const DOUBLE_CLICK: &str = "Double click on a server";
pub const RIGHT_CLICK_PASTES: &str = "A right click in the terminal pastes";
pub const SCROLLBACK_LINES: &str = "Lines of history in a terminal";
pub const SCROLLBACK_NOTE: &str = "For new tabs. More lines need more memory.";
pub const CONNECT_LIMIT: &str = "Seconds to wait for a server that does not answer";
pub const CONNECT_LIMIT_NOTE: &str = "For new connections.";

pub fn theme(choice: ThemeChoice) -> &'static str {
    match choice {
        ThemeChoice::System => "Like Windows",
        ThemeChoice::Light => "Light",
        ThemeChoice::Dark => "Dark",
    }
}

pub fn double_click(choice: DoubleClick) -> &'static str {
    match choice {
        DoubleClick::Shell => "Opens a new shell",
        DoubleClick::Sessions => "Shows its sessions first",
    }
}

pub fn not_in_range<T: Display>(range: &RangeInclusive<T>) -> String {
    format!(
        "Not used: enter a number from {} to {}.",
        range.start(),
        range.end()
    )
}

pub fn settings_not_saved(error: &str) -> String {
    format!("The settings count until mRemoteX closes, but they are not saved: {error}.")
}
