//! The state of a session.

use mrx_ssh::{HostId, SshError};

use crate::visible::visible;

pub const START_HINT: &str =
    "Double-click a server on the left, or enter user@host:port above and press Connect.";
pub const CLOSE_TAB: &str = "Close tab";
pub const ALL_TABS: &str = "All tabs";
pub const NOT_CONNECTED_YET: &str = "Not connected yet";
pub const CONNECTING: &str = "Connecting…";
pub const CONNECTED: &str = "Connected";
pub const CONNECTION_CLOSED: &str = "Connection closed";

// In the list of all tabs, where a longer reason has no room.
pub const TRYING_AGAIN: &str = "Trying again";
pub const NO_CONNECTION: &str = "No connection";
pub const SHELL_IS_OVER: &str = "Not running";

pub const SESSION_BROKE: &str =
    "Connection closed: the session stopped because of an internal error.";

/// The last line of a terminal without a session.
pub const WAITING_LINE: &str =
    "Not connected yet. Press Enter to connect, Ctrl+D to close the tab.";
pub const LOST_LINE: &str = "Connection lost. Press Enter to reconnect, Ctrl+D to close the tab.";
pub const CLOSED_LINE: &str =
    "Connection closed. Press Enter to reconnect, Ctrl+D to close the tab.";
pub const FAILED_LINE: &str = "Not connected. Press Enter to try again, Ctrl+D to close the tab.";

/// Safe to show: the name can come from an imported file.
pub fn address(host: &HostId) -> String {
    let name: String = host.host().chars().map(visible).collect();
    match name.contains(':') {
        true => format!("[{name}]:{}", host.port()),
        false => format!("{name}:{}", host.port()),
    }
}

/// The name of a connection and what a program there has set.
pub fn named_title(name: &str, title: &str) -> String {
    format!("{name} — {title}")
}

pub fn tab_hint(name: &str, address: &str) -> String {
    format!("{name}\n{address}")
}

pub fn shell_exited(status: u32) -> String {
    format!("{CONNECTION_CLOSED} (exit status {status})")
}

pub fn session_failed(error: &SshError) -> String {
    match error {
        SshError::HostKeyNotSaved(reason) => {
            format!("Not connected: you accepted the host key, but it was not saved: {reason}")
        }
        SshError::ConnectionLost => format!("Disconnected: {error}"),
        SshError::Network(detail) => format!("Not connected: {detail}"),
        _ => format!("Not connected: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_that_was_not_saved_is_not_a_refusal() {
        let refused = session_failed(&SshError::HostKeyRejected);
        assert_eq!(refused, "Not connected: the host key was not accepted");
        let not_saved = session_failed(&SshError::HostKeyNotSaved("disk full".into()));
        assert!(not_saved.contains("you accepted"), "{not_saved}");
        assert!(not_saved.ends_with(": disk full"), "{not_saved}");
    }

    #[test]
    fn an_address_hides_and_reorders_nothing() {
        let host = HostId::new("web\u{202e}10-\u{200b}\x1b[2J", 22);
        assert_eq!(address(&host), "web\u{fffd}10-\u{fffd}\u{fffd}[2j:22");
        assert_eq!(address(&HostId::new("::1", 22)), "[::1]:22");
    }
}
