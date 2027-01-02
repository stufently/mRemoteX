//! `Debug` for types with names, addresses and users. A text for a panic or a log says only
//! which kind it is.

use std::fmt::{Debug, Formatter, Result};

use crate::address::Address;
use crate::document::HostRecord;
use crate::session::{Account, SavedSession, SavedTab, SeenEnd, SessionState};
use crate::tree::NodeKind;

impl Debug for NodeKind {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str(match self {
            Self::Folder => "Folder",
            Self::Server { .. } => "Server",
            Self::Foreign { .. } => "Foreign",
        })
    }
}

impl Debug for Address {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str("Address")
    }
}

impl Debug for HostRecord {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str("HostRecord")
    }
}

impl Debug for SavedTab {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::Server(id) => write!(f, "Server({id})"),
            Self::Address { .. } => f.write_str("Address"),
            Self::Local(_) => f.write_str("Local"),
            Self::Tmux { server, .. } => write!(f, "Tmux({server})"),
        }
    }
}

impl Debug for SavedSession {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str("SavedSession")
    }
}

impl Debug for SeenEnd {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str("SeenEnd")
    }
}

impl Debug for Account {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str("Account")
    }
}

/// Of folders, commands and so on only how many there are.
impl Debug for SessionState {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.debug_struct("SessionState")
            .field("tabs", &self.tabs)
            .field("active", &self.active)
            .field("expanded", &self.expanded)
            .field("folders", &self.folders.len())
            .field("launch", &self.launch.len())
            .field("clipboard", &self.clipboard.len())
            .field("seen", &self.seen.len())
            .field("pinned", &self.pinned.len())
            .finish()
    }
}
