//! Shells on this computer, in a pseudo terminal. This crate knows nothing about the GUI.

mod session;
mod shells;
mod wsl;

pub use session::{LocalEnd, LocalHandle, LocalSink, spawn_local};
pub use shells::{LocalShell, System, ThisComputer, installed_shells};
pub use wsl::parse_wsl_list;
