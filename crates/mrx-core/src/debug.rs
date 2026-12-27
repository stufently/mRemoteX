//! `Debug` for types with names, addresses and users. A text for a panic or a log says only
//! which kind it is.

use std::fmt::{Debug, Formatter, Result};

use crate::address::Address;
use crate::document::{HostRecord, SavedTab};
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
        }
    }
}
