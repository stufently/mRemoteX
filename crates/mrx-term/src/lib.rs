//! Terminal model and input encoding. This crate knows nothing about the GUI.

mod input;
mod model;
mod mouse;
mod screen;
mod selection;
mod stream;

pub use input::{KeyPress, encode_key, encode_paste, paste_needs_confirmation};
pub use model::{GridSize, InputMode, TerminalModel};
pub use mouse::{MouseAction, MouseButton, MouseEvent, MouseMode, encode_mouse};
pub use screen::{DEFAULT_BG, DEFAULT_FG, Rgb, Run, RunStyle, Screen};
pub use selection::SelectionKind;
pub use stream::Copied;
