//! Every user-visible string of the application lives here.

use std::fmt::Display;

pub const APP_TITLE: &str = "mRemoteX";
pub const NO_CONNECTION: &str = "No connection";
pub const CANCEL: &str = "Cancel";
pub const PASTE: &str = "Paste";
pub const PASTE_WARNING: &str = "The program in the terminal may run these lines at once.";

pub fn paste_title(lines: usize) -> String {
    match lines {
        1 => "Paste a line that ends with Enter?".into(),
        _ => format!("Paste {lines} lines?"),
    }
}

pub fn window_open_failed(error: impl Display) -> String {
    format!("mRemoteX could not open its window and will close.\n\n{error:#}")
}

pub fn internal_error(location: impl Display) -> String {
    format!("mRemoteX ran into an internal error.\n\nLocation: {location}")
}
