//! Connections: the tree of folders and servers, inherited settings and the commands
//! that change them. This crate knows nothing about the disk, the network and the GUI.
//!
//! `Tree`, `Props`, `Resolved`, `Command` and `Import` have no `Debug`: a login command can hold
//! what somebody should not have typed there. `debug.rs` writes others without names and addresses.

mod address;
mod command;
mod debug;
mod document;
mod import;
mod login;
mod origin;
mod props;
mod session;
mod tree;

pub use address::{
    Address, AddressError, clean_description, clean_host, clean_line, clean_name,
    is_control_or_break, normal_host, parse_address,
};
pub use command::{
    Before, Command, CommandError, LoginChange, SecretKind, Undecided, can_be_saved,
};
pub use document::{Document, HostRecord, Secrets};
pub use import::{
    Expect, ExpectedLogin, ExpectedPassword, Import, ImportNode, ImportOptions, ImportPlan,
    MAX_IMPORT_NODES, MAX_IMPORT_TEXT_BYTES, MAX_IMPORT_VALUE_BYTES,
};
pub use origin::{Origin, OriginSource};
pub use props::{
    AuthKind, DEFAULT_KEEPALIVE_SECS, Props, Resolved, Secret, SecretId, SecretSource, Source,
    Sourced,
};
pub use session::{Account, Agent, SavedSession, SavedTab, SeenEnd, SessionState};
pub use tree::{BadNode, MAX_DEPTH, Node, NodeId, NodeKind, Protocol, Tree};
