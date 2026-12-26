//! The keys of servers.

use std::path::Path;

use mrx_ssh::{HostId, HostKeyError};

use super::address;
use crate::visible::visible;

pub const UNKNOWN_KEY: &str = "Do you trust this server?";
pub const UNKNOWN_KEY_TEXT: &str = "mRemoteX has not seen this server before. \
    Compare the fingerprint with the one that the owner of the server gives you.";
pub const TRUST: &str = "Trust and connect";
pub const CHANGED_KEY: &str = "The key of the server has changed";
pub const CHANGED_KEY_TEXT: &str = "Somebody may be intercepting the connection, or the server \
    was reinstalled. mRemoteX did not connect.";
pub const CHANGED_KEY_ADVICE: &str = "If you know why the key has changed: close this message, \
    right-click the tab and choose “Replace server key…”.";
pub const REPLACE_KEY_COMMAND: &str = "Replace server key…";
pub const REPLACE_KEY: &str = "Replace the key of this server?";
pub const REPLACE_KEY_TEXT: &str = "Do this only if you know why the key has changed, for \
    example because the server was reinstalled. If somebody is intercepting the connection, \
    they will get your password. Compare “Fingerprint now” with the one that the owner of \
    the server gives you.";
pub const REPLACE: &str = "Replace key";
pub const SERVER: &str = "Server";
pub const ALGORITHM: &str = "Algorithm";
pub const FINGERPRINT: &str = "Fingerprint";
pub const OLD_FINGERPRINT: &str = "Trusted fingerprint";
pub const NEW_FINGERPRINT: &str = "Fingerprint now";

/// The error can name a host from the file.
pub fn known_hosts_unusable(error: &HostKeyError, path: &Path) -> String {
    let error: String = error.to_string().chars().map(visible).collect();
    format!(
        "mRemoteX does not connect, because it cannot check the keys of servers: {error}.\n\
         File: {}\n\
         The file was left as it is. Repair it or move it away, then start mRemoteX again.",
        path.display()
    )
}

pub fn key_replaced(host: &HostId) -> String {
    format!(
        "The key of {} was replaced. You can connect again.",
        address(host)
    )
}

pub fn key_not_replaced(host: &HostId, error: &HostKeyError) -> String {
    let next = match error {
        HostKeyError::Changed { .. } | HostKeyError::NotShown => {
            ". Connect again and compare the fingerprints"
        }
        _ => "",
    };
    format!(
        "The key of {} was not replaced: {error}{next}.",
        address(host)
    )
}
