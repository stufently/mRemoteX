//! Servers that want to copy.

pub const ALLOW_FOR_SERVER: &str = "Allow for this server";
pub const NOT_NOW: &str = "Not now";
pub const NEVER: &str = "Never";
/// The next text brings the question again.
pub const ASK_AGAIN: &str = "Ask again";
pub const TOO_LONG_TO_COPY: &str =
    "The text from the server is too long for the clipboard. Nothing was copied.";

/// `server` is safe to show.
pub fn wants_to_copy(server: &str) -> String {
    format!("{server} wants to copy text to the clipboard.")
}

/// In the menu of a server.
pub fn clipboard_answer(allow: bool) -> &'static str {
    match allow {
        true => "Clipboard: allowed",
        false => "Clipboard: never",
    }
}
