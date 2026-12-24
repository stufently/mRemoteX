//! SSH connections and PTY sessions. This crate knows nothing about the GUI.

mod hostkey;

pub use hostkey::{HostId, HostKeyError, HostKeyStatus, HostKeyStore, fingerprint};
