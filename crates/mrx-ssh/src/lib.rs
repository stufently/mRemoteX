//! SSH connections and PTY sessions. This crate knows nothing about the GUI.

mod auth;
mod error;
mod hostkey;
mod session;
mod shell;
mod transport;

pub use auth::AuthMethod;
pub use error::SshError;
pub use hostkey::{HostId, HostKeyError, HostKeyStatus, HostKeyStore, fingerprint};
pub use session::{
    ConnectRequest, HostKeyPrompt, HostKeyQuestion, PtySize, SessionEvent, SessionHandle,
    SessionSink, Timeouts, spawn_session,
};
