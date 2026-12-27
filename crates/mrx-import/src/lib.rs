//! Reads the connections of other programs. This crate knows nothing about the GUI, and it
//! never writes a file.
//!
//! What it makes is always a list that `mrx-core` takes: a bad entry becomes a note.
//! `ConfCons` and `Contents` have no `Debug`: they hold somebody's servers.

mod contents;
mod mremoteng;
mod note;

pub use contents::Contents;
pub use mremoteng::{ConfCons, OpenError};
pub use note::{Note, NoteKind};
