//! Every user-visible string of the application lives here.

use std::fmt::Display;

pub const APP_TITLE: &str = "mRemoteX";
pub const NO_CONNECTION: &str = "No connection";

pub fn window_open_failed(error: impl Display) -> String {
    format!("mRemoteX could not open its window and will close.\n\n{error:#}")
}

pub fn internal_error(location: impl Display) -> String {
    format!("mRemoteX ran into an internal error.\n\nLocation: {location}")
}
