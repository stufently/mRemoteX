//! Reads the connections of other programs. This crate knows nothing about the GUI, and it
//! never writes a file.
//!
//! What it makes is always a list that `mrx-core` takes: a bad entry becomes a note.
//! `ConfCons`, `Contents` and `Machine` have no `Debug`: they hold somebody's servers
//! or variables.

mod contents;
mod mremoteng;
mod note;
mod parallel;
mod ssh_config;

pub use contents::Contents;
pub use mremoteng::{ConfCons, FileKey, OpenError, Protection, WrongPassword};
pub use note::{Note, NoteKind};
pub use parallel::Cancelled;
pub use ssh_config::{Machine, SshConfigError, read_ssh_config};
