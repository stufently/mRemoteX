//! Which server a key belongs to.

use std::fmt;

use mrx_core::normal_host;

/// Server address in one spelling, see `normal_host`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HostId {
    host: String,
    port: u16,
}

impl HostId {
    pub fn new(host: &str, port: u16) -> Self {
        let host = normal_host(host);
        Self { host, port }
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn port(&self) -> u16 {
        self.port
    }
}

/// An address does not get into a panic or a log.
impl fmt::Debug for HostId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HostId")
    }
}
