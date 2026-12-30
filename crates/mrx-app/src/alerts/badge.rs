//! The number on the taskbar button: how many agents surely wait.

use gpui_kit::{App, Window};

use super::System;

#[derive(Default)]
pub struct Badge {
    count: usize,
}

impl Badge {
    pub fn set(&mut self, _: usize, _: &dyn System, _: &Window, _: &App) {}

    /// The taskbar has a new button.
    pub fn show_again(&self, _: &dyn System, _: &Window, _: &App) {}
}
