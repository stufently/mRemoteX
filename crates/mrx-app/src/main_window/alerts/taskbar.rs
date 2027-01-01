//! What the report says of the taskbar button.

use gpui_kit::Context;

use crate::load_test::Taskbar;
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
}
