//! What the alerts need from Windows and GPUI has not.

use gpui_kit::{App, Task, Window};
use tokio::sync::mpsc::UnboundedReceiver;

/// Nothing here tells of an error: without alerts the window and the terminals still work. Tests
/// have another one, because they must leave nothing on a computer.
pub trait System {
    /// Before the first alert of this run, and never without one.
    fn register(&self);

    /// One flash of the taskbar button. Windows does not say if it has shown an alert.
    fn flash(&self, window: &Window);

    /// The number on the taskbar button. Zero takes it away.
    fn show_number(&self, count: usize, window: &Window, cx: &App);

    /// Something comes each time when there is a new taskbar button, without a number. Only the
    /// first call gets it.
    fn new_buttons(&self) -> Option<UnboundedReceiver<()>>;

    /// Takes all alerts away at the end of the program: a click would lead nowhere.
    fn clear(&self, cx: &App) -> Task<()>;
}

/// Shows nothing.
pub struct NoSystem;

impl System for NoSystem {
    fn register(&self) {}

    fn flash(&self, _: &Window) {}

    fn show_number(&self, _: usize, _: &Window, _: &App) {}

    fn new_buttons(&self) -> Option<UnboundedReceiver<()>> {
        None
    }

    fn clear(&self, _: &App) -> Task<()> {
        Task::ready(())
    }
}
