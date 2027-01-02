//! Terminal model and input encoding. This crate knows nothing about the GUI.

mod input;
mod link;
mod model;
mod mouse;
mod screen;
mod search;
mod selection;
mod stream;

/// What `TerminalModel::take_programs` gives.
pub use mrx_agent::program::ProgramEvent;

pub use input::{KeyPress, encode_key, encode_paste, paste_needs_confirmation};
pub use link::{Doubt, Link, WebAddress};
pub use model::{GridSize, InputMode, TerminalModel};
pub use mouse::{MouseAction, MouseButton, MouseEvent, MouseMode, encode_mouse};
pub use screen::{DEFAULT_BG, DEFAULT_FG, Rgb, Run, RunStyle, Screen};
pub use search::{Progress, Query, SearchDirection, Step};
pub use selection::SelectionKind;
pub use stream::{Copied, Message, Offers, Programs};
