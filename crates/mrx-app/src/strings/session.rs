//! The connect form and the state of a session.

use std::path::Path;

use mrx_ssh::{HostId, SshError};

use crate::connect_form::FormError;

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

pub fn address(host: &HostId) -> String {
    match host.host() {
        ipv6 if ipv6.contains(':') => format!("[{ipv6}]:{}", host.port()),
        name => format!("{name}:{}", host.port()),
    }
}

pub fn shell_exited(status: u32) -> String {
    format!("{CONNECTION_CLOSED} (exit status {status})")
}

pub fn session_failed(error: &SshError, known_hosts: &Path) -> String {
    match error {
        SshError::HostKeyNotSaved(reason) => format!(
            "Not connected: you accepted the host key, but it could not be saved in {}: {reason}",
            known_hosts.display()
        ),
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
        let path = Path::new("known_hosts.json");
        let refused = session_failed(&SshError::HostKeyRejected, path);
        assert_eq!(refused, "Not connected: the host key was not accepted");
        let not_saved = SshError::HostKeyNotSaved("disk full".into());
        let not_saved = session_failed(&not_saved, path);
        assert!(not_saved.contains("you accepted"), "{not_saved}");
        assert!(
            not_saved.ends_with("known_hosts.json: disk full"),
            "{not_saved}"
        );
    }
}
