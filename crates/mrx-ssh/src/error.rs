//! Why a session failed, in words that are safe to show.

use crate::hostkey::HostKeyError;
use crate::visible;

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
    #[error("the disk with the private key file did not answer in time")]
    KeyFileTimeout,
    #[error("the key file is not an OpenSSH, PEM or PuTTY private key")]
    KeyFileInvalid,
    #[error("this is a public key: choose the private key, the file without .pub")]
    KeyFilePublic,
    /// Of an EC key in PEM: russh cannot decrypt it.
    #[error(
        "this old format of an encrypted key is not supported: convert it with \
         ssh-keygen -p -f <file>"
    )]
    KeyFileOldEncryption,
    #[error("the passphrase of the private key is missing or wrong")]
    WrongPassphrase,
    #[error("the server refused the login")]
    AuthFailed,
    /// Somebody closed the question without an answer.
    #[error("the login was cancelled")]
    LoginCancelled,
    /// What was sent is right, but the server wants more.
    #[error("the server also asks for a way to log in that is not supported")]
    UnsupportedMethod,
    #[error("the connection was lost")]
    ConnectionLost,
    #[error("SSH protocol error: {0}")]
    Protocol(String),
}

impl SshError {
    pub(crate) fn not_saved(error: &HostKeyError) -> Self {
        Self::HostKeyNotSaved(printable(&error.to_string()))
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
    visible::printable(text, MAX_DETAIL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_text_is_made_printable() {
        assert_eq!(printable(&"x".repeat(1000)).len(), MAX_DETAIL);

        let error = russh::Error::InvalidConfig("bad\x07".to_owned());
        assert!(!SshError::protocol(&error).to_string().contains('\x07'));
    }
}
