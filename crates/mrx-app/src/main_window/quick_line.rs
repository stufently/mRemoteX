//! The line for a quick connection. Without tabs it is always there, and otherwise only while
//! somebody wants it: it takes room from the terminal.

use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Window};

use super::MainWindow;
use super::keys::QuickConnection;

impl MainWindow {
    pub(super) fn has_quick_line(&self) -> bool {
        // A tester needs its buttons all the time.
        self.load_test || self.quick_line || self.tabs.active().is_none()
    }

    pub(super) fn open_quick_line(
        &mut self,
        _: &QuickConnection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // An open question is about something else.
        if window.has_active_dialog(cx) || self.stage.workspace().is_none() {
            return;
        }
        self.quick_line = self.tabs.active().is_some();
        self.form.update(cx, |form, cx| form.begin(window, cx));
        cx.notify();
    }

    /// The user does not want to connect.
    pub(super) fn give_up_quick_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.active().is_none() {
            return;
        }
        self.close_quick_line(window, cx);
        self.focus_active(window, cx);
    }

    pub(super) fn close_quick_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.quick_line = false;
        self.address_problem = None;
        self.form.update(cx, |form, cx| form.clear(window, cx));
        cx.notify();
    }
}
