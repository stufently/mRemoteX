//! Which tab is shown.

use gpui_kit::{Context, Focusable as _, Window};

use crate::main_window::MainWindow;
use crate::main_window::keys::{NextTab, PreviousTab};
use crate::session_tab::TabState;

impl MainWindow {
    /// After a click on the tab. The bar itself brings that tab into view, together
    /// with a part of the next one.
    pub(in crate::main_window) fn select_tab(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tabs.activate(index);
        self.show_active(window, cx);
        let active = self.tabs.active_tab();
        let waiting =
            active.filter(|tab| matches!(tab.state, TabState::Waiting) && !tab.comes_back());
        if let Some(id) = waiting.map(|tab| tab.id) {
            self.reconnect(id, window, cx);
        }
    }

    pub(in crate::main_window) fn move_tab(
        &mut self,
        from: usize,
        to: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tabs.move_tab(from, to);
        self.show_active(window, cx);
    }

    pub(in crate::main_window) fn next_tab(
        &mut self,
        _: &NextTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tabs.next();
        self.show_active(window, cx);
        self.scroll_to_active_tab();
    }

    pub(in crate::main_window) fn previous_tab(
        &mut self,
        _: &PreviousTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tabs.prev();
        self.show_active(window, cx);
        self.scroll_to_active_tab();
    }

    /// Only the active terminal draws. It gets the keyboard, or the form does.
    pub(in crate::main_window) fn show_active(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let active = self.tabs.active();
        for (index, tab) in self.tabs.iter().enumerate() {
            let visible = active == Some(index);
            tab.view
                .update(cx, |view, cx| view.set_visible(visible, cx));
        }
        // A shell of the last time. All of them at the start would be too many at once.
        let active = self.tabs.active_tab();
        let shell = active.filter(|tab| tab.is_local() && matches!(tab.state, TabState::Waiting));
        if let Some(id) = shell.map(|tab| tab.id) {
            self.start_shell(id, window, cx);
        }
        self.watch_tabs(window, cx);
        self.focus_active(window, cx);
        self.show_questions(window, cx);
        self.remember_tabs(cx);
        cx.notify();
    }

    /// Not while somebody may be typing a password into the question of a login.
    pub(in crate::main_window) fn focus_active(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus_waits = self.login_dialog.is_some();
        if self.focus_waits {
            return;
        }
        match self.tabs.active_tab() {
            Some(tab) => tab.view.focus_handle(cx).focus(window, cx),
            None => self.form.update(cx, |form, cx| form.focus(window, cx)),
        }
    }
}
