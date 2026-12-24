//! Why a session failed, in words that are safe to show.

use std::error::Error as _;

use crate::hostkey::HostKeyError;

const MAX_DETAIL: usize = 300;

/// No text here contains a secret or a control character.
#[derive(Debug, thiserror::Error)]
pub enum SshError {
    #[error("the server did not answer in time")]
    ConnectTimeout,
    #[error("cannot connect: {0}")]
    Network(String),
    #[error("the host key was not accepted")]
    HostKeyRejected,
    #[error("the host key has changed: it was {old}, now it is {new}")]
    HostKeyChanged { old: String, new: String },
    /// The user agreed to the key. The text says why it was not saved.
    #[error("the accepted host key could not be saved: {0}")]
    HostKeyNotSaved(String),
    #[error("cannot read the private key file")]
    KeyFileUnreadable,
    #[error("the key file is not an OpenSSH, PEM or PuTTY private key")]
    KeyFileInvalid,
    #[error("the passphrase of the private key is missing or wrong")]
    WrongPassphrase,
    #[error("the server refused the login")]
    AuthFailed,
    #[error("the server asks for more than a password, which is not supported yet")]
    UnsupportedPrompt,
    #[error("the connection was lost")]
    ConnectionLost,
    #[error("SSH protocol error: {0}")]
    Protocol(String),
}

impl SshError {
    pub(crate) fn not_saved(error: &HostKeyError) -> Self {
        let reason = match error.source() {
            Some(source) => format!("{error}: {source}"),
            None => error.to_string(),
        };
        Self::HostKeyNotSaved(printable(&reason))
    }

    pub(crate) fn network(error: &std::io::Error) -> Self {
        match error.kind() {
            std::io::ErrorKind::TimedOut => Self::ConnectTimeout,
            _ => Self::Network(printable(&error.to_string())),
        }
    }

    pub(crate) fn protocol(error: &russh::Error) -> Self {
        use russh::Error as E;
        match error {
            E::IO(_)
            | E::Disconnect
            | E::HUP
            | E::ConnectionTimeout
            | E::KeepaliveTimeout
            | E::InactivityTimeout
            | E::SendError
            | E::RecvError => Self::ConnectionLost,
            // Some of these quote the server.
            other => Self::Protocol(printable(&other.to_string())),
        }
    }
}

/// Text that may come from the server, made safe for a one-line message.
pub(crate) fn printable(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(MAX_DETAIL)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_text_is_made_printable() {
        assert_eq!(printable("a\x1b[2J\r\nb\u{9b}c"), "a [2J  b c");
        assert_eq!(printable(&"x".repeat(1000)).len(), MAX_DETAIL);

        let error = russh::Error::InvalidConfig("bad\x07".to_owned());
        assert!(!SshError::protocol(&error).to_string().contains('\x07'));
    }
}
