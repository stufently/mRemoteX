//! The number on the taskbar button: how many agents surely wait.

use gpui_kit::{App, Window};

use super::System;

#[derive(Default)]
pub struct Badge {
    count: usize,
}

impl Badge {
    pub fn set(&mut self, count: usize, system: &dyn System, window: &Window, cx: &App) {
        if self.count != count {
            self.count = count;
            system.show_number(count, window, cx);
        }
    }

    /// The taskbar has a new button.
    pub fn show_again(&self, system: &dyn System, window: &Window, cx: &App) {
        if self.count != 0 {
            system.show_number(self.count, window, cx);
        }
    }
}
