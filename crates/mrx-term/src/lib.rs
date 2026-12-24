//! Terminal model and input encoding. This crate knows nothing about the GUI.

mod model;
mod screen;
mod stream;

pub use model::{GridSize, InputMode, TerminalModel};
pub use screen::{DEFAULT_BG, DEFAULT_FG, Rgb, Run, RunStyle, Screen};
