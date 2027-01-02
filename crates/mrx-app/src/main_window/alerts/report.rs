//! What the report says of the taskbar button and of the notifications.

use gpui_kit::Context;

use crate::alerts::permission;
use crate::load_test::{Notified, Taskbar};
use crate::main_window::MainWindow;

impl MainWindow {
    pub(in crate::main_window) fn taskbar(&self, cx: &Context<Self>) -> Taskbar {
        let agents = self.stage.agents();
        Taskbar {
            waiting: agents.map_or(0, |agents| agents.read(cx).waiting().len()),
            told: self.telling.system.told(),
            new_buttons: self.telling.new_buttons,
        }
    }

    pub(in crate::main_window) fn notified(&self, cx: &Context<Self>) -> Notified {
        Notified {
            asked: self.telling.asked,
            clicks: self.telling.clicks,
            permission: permission(cx),
        }
    }
}
