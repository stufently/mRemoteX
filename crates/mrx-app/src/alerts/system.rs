//! What the alerts need from Windows and GPUI has not.

use gpui_kit::{App, Task, Window};
use tokio::sync::mpsc::UnboundedReceiver;

use super::{Permission, Told};

/// Nothing here tells of an error: without alerts the window and the terminals still work. Tests
/// have another one, because they must leave nothing on a computer.
pub trait System {
    /// Gives the alerts to come their icon. They also come without one.
    fn prepare(&self, cx: &App);

    /// Marks the taskbar button until somebody opens the window. Windows does not say if it has
    /// shown an alert.
    fn flash(&self, window: &Window);

    /// The number on the taskbar button. Zero takes it away.
    fn show_number(&self, count: usize, window: &Window, cx: &App);

    /// How the last call for that number has ended. The report is the only place that says it.
    fn told(&self) -> Told;

    /// Something comes each time when there is a new taskbar button, without a number. Only the
    /// first call gets it.
    fn new_buttons(&self) -> Option<UnboundedReceiver<()>>;

    /// Whether Windows shows our alerts. It can take a while.
    fn permission(&self, cx: &App) -> Task<Permission>;

    /// Takes all alerts away, also those of a run before: a click on them would lead nowhere.
    fn clear(&self, cx: &App) -> Task<()>;
}

/// Shows nothing.
pub struct NoSystem;

impl System for NoSystem {
    fn prepare(&self, _: &App) {}

    fn flash(&self, _: &Window) {}

    fn show_number(&self, _: usize, _: &Window, _: &App) {}

    fn told(&self) -> Told {
        Told::default()
    }

    fn new_buttons(&self) -> Option<UnboundedReceiver<()>> {
        None
    }

    fn permission(&self, _: &App) -> Task<Permission> {
        Task::ready(Permission::Unasked)
    }

    fn clear(&self, _: &App) -> Task<()> {
        Task::ready(())
    }
}
