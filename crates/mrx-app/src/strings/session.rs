//! The connect form and the state of a session.

use mrx_ssh::{HostId, SshError};

use crate::connect_form::FormError;
use crate::visible::visible;

pub const HOST: &str = "Host";
pub const HOST_EXAMPLE: &str = "server.example.com";
pub const PORT: &str = "Port";
pub const PORT_EXAMPLE: &str = "22";
pub const USER: &str = "User";
pub const USER_EXAMPLE: &str = "root";
pub const KEY_FILE: &str = "Key file (empty: use password)";
pub const KEY_FILE_EXAMPLE: &str = r"C:\Users\me\.ssh\id_ed25519";
pub const SECRET: &str = "Password / passphrase";
pub const CONNECT: &str = "Connect";
pub const CONNECT_MANY: &str = "Connect ×10";
pub const START_HINT: &str = "Fill in the fields above and press Connect.";

pub fn form_error(error: FormError) -> &'static str {
    match error {
        FormError::HostEmpty => "Enter the host.",
        FormError::UserEmpty => "Enter the user.",
        FormError::BadPort => "The port must be a number from 1 to 65535.",
        FormError::SecretOrKeyRequired => "Enter a password or the path of a key file.",
    }
}

pub const CLOSE_TAB: &str = "Close tab";
pub const CONNECTING: &str = "Connecting…";
pub const CONNECTED: &str = "Connected";
pub const CONNECTION_CLOSED: &str = "Connection closed";
pub const SESSION_BROKE: &str =
    "Connection closed: the session stopped because of an internal error.";

const LOGIN_NEEDS_MORE: &str = "Not connected: the password or the passphrase is missing or \
    wrong, or the server asks for more, such as a code. The program cannot ask for it yet.";

/// Safe to show: the name can come from an imported file.
pub fn address(host: &HostId) -> String {
    let name: String = host.host().chars().map(visible).collect();
    match name.contains(':') {
        true => format!("[{name}]:{}", host.port()),
        false => format!("{name}:{}", host.port()),
    }
}

pub fn shell_exited(status: u32) -> String {
    format!("{CONNECTION_CLOSED} (exit status {status})")
}

pub fn session_failed(error: &SshError) -> String {
    match error {
        // Nobody can cancel anything yet: the window has no questions for a login.
        SshError::LoginCancelled => LOGIN_NEEDS_MORE.to_owned(),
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
    fn a_login_without_an_answer_names_what_is_missing() {
        let text = session_failed(&SshError::LoginCancelled);
        assert!(text.contains("password") && text.contains("code"), "{text}");
        assert!(!text.contains("cancelled"), "{text}");
    }

    #[test]
    fn an_address_hides_and_reorders_nothing() {
        let host = HostId::new("web\u{202e}10-\u{200b}\x1b[2J", 22);
        assert_eq!(address(&host), "web\u{fffd}10-\u{fffd}\u{fffd}[2j:22");
        assert_eq!(address(&HostId::new("::1", 22)), "[::1]:22");
    }
}
