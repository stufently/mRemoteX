//! SSH connections and PTY sessions. This crate knows nothing about the GUI.

mod auth;
mod error;
mod hostkey;
mod login;
mod request;
mod session;
mod shell;
mod transport;
mod visible;

/// The helpers of `tests/` name this crate from outside.
#[cfg(test)]
extern crate self as mrx_ssh;
#[cfg(test)]
#[path = "../tests/common/store.rs"]
mod test_store;

pub use auth::AuthMethod;
pub use error::SshError;
pub use hostkey::{
    HostId, HostKeyError, HostKeyStatus, HostKeyStore, KnownHostsFile, SaveKeysError, fingerprint,
};
pub use login::{LoginPrompt, LoginQuestion, NoLogin, Refused, ServerPrompt};
pub use request::{ConnectRequest, PtySize, Timeouts};
pub use session::{
    HostKeyPrompt, HostKeyQuestion, SessionEvent, SessionHandle, SessionSink, spawn_session,
};
pub use visible::visible;
