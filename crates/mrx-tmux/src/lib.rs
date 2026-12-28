//! Speaks to tmux: the text of the commands and what the answers mean. This crate knows
//! nothing about the network and the GUI: whoever calls it runs the commands.
//!
//! Names, folders and all that tmux prints come from outside. They go to the server only
//! quoted, on the standard input of a script, and are not cleaned for the screen here.
//! No `Debug` shows them.

pub mod attach;
pub mod create;
pub mod end;
mod key;
mod mark;
pub mod poll;
mod quote;
mod script;
mod trouble;
mod version;

pub use key::SessionKey;
pub use mark::Mark;
pub use script::Script;
pub use version::Version;
