//! What the agents on a server are doing: the states and the rules by which they change. This
//! crate knows nothing about the network, tmux and the GUI, and has no clock: time is a parameter.
//!
//! A state is never made up: it is what an agent has reported, a guess that is marked as one, or
//! Unknown. The message of an agent comes from outside: it is cut, not cleaned for the screen, and
//! no `Debug` shows it.

pub mod dialog;
pub mod hook;
pub mod program;
mod rules;
pub mod said;
mod seen;
mod status;

pub use rules::Pane;
pub use seen::{PaneId, Seen};
pub use status::{Raw, Reason, Shown, Source, Stamp, Status, most_important, summary};
