//! Sets up the hooks of the agents on a server: finds the agents, changes the text of their settings
//! and writes it back. This crate has the scripts and reads what they print; whoever calls it runs
//! them. Nothing changes on the server without `write::script`, and `picture::script`, which only adds a
//! file of its own.
//!
//! The settings belong to somebody else and can have keys in them. Their bytes stay as they are
//! around our entries, and where their form leaves a doubt nothing is changed. They are never on a
//! command line, in an error or in a `Debug`.
//!
//! The order: `find::script` and `find::read`, then `rows` for the window, and with the consent of
//! the person `write::script` and `write::read`. After a write look for the agents again and take
//! the end from `write::check`: an answer can get lost.

pub mod edit;
pub mod find;
pub mod picture;
mod rows;
mod version;
pub mod write;

pub use rows::{Goal, Row, State, rows};
pub use version::Installed;

/// What both scripts begin with.
const PATHS: &str = include_str!("paths.sh");
