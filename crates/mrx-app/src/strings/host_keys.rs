//! The keys of servers.

use std::error::Error;
use std::path::Path;

pub const UNKNOWN_KEY: &str = "Do you trust this server?";
pub const UNKNOWN_KEY_TEXT: &str = "mRemoteX has not seen this server before. \
    Compare the fingerprint with the one that the owner of the server gives you.";
pub const TRUST: &str = "Trust and connect";
pub const CHANGED_KEY: &str = "The key of the server has changed";
pub const CHANGED_KEY_TEXT: &str = "Somebody may be intercepting the connection, or the server \
    was reinstalled. mRemoteX did not connect.";
pub const SERVER: &str = "Server";
pub const ALGORITHM: &str = "Algorithm";
pub const FINGERPRINT: &str = "Fingerprint";
pub const OLD_FINGERPRINT: &str = "Trusted fingerprint";
pub const NEW_FINGERPRINT: &str = "Fingerprint now";
pub const KNOWN_HOSTS_NOT_READ: &str = "an internal error stopped the reading of the file";

pub fn loading_known_hosts(path: &Path) -> String {
    format!(
        "Reading the trusted keys of servers. mRemoteX can connect as soon as this is done.\n\
         File: {}",
        path.display()
    )
}

pub fn known_hosts_unusable(error: &dyn Error, path: &Path) -> String {
    let mut reason = error.to_string();
    let mut source = error.source();
    while let Some(error) = source {
        reason = format!("{reason}: {error}");
        source = error.source();
    }
    format!(
        "mRemoteX does not connect, because it cannot check the keys of servers: {reason}.\n\
         File: {}\n\
         The file was left as it is. Repair it or move it away, then start mRemoteX again.",
        path.display()
    )
}

pub fn changed_key_advice(path: &Path) -> String {
    format!(
        "If you know why the key has changed: this prototype has no command to replace a key. \
         Close mRemoteX, remove the entry of the server from the file below and start mRemoteX \
         again.\n{}",
        path.display()
    )
}
