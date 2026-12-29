//! The sessions of a server, before anything begins there.

pub const LOOKING_FOR_SESSIONS: &str = "Looking for sessions…";
pub const OPEN_SHELL: &str = "New shell";

/// `server` is safe to show.
pub fn sessions_on(server: &str) -> String {
    format!("Sessions on {server}")
}
