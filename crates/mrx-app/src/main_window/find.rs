//! The search in the terminal on the screen. Each tab has its own one.

use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Window};

use super::MainWindow;
use super::keys::FindInTerminal;
use crate::search_bar::{Closed, SearchBar};

impl MainWindow {
    pub(super) fn find_in_terminal(
        &mut self,
        _: &FindInTerminal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // An open question is about something else.
        if window.has_active_dialog(cx) {
            return;
        }
        let Some(id) = self.tabs.active_tab().map(|tab| tab.id) else {
            return;
        };
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let view = tab.view.clone();
        let bar = tab.search.get_or_insert_with(|| {
            let bar = cx.new(|cx| SearchBar::new(view, window, cx));
            cx.subscribe_in(&bar, window, move |main, _, _: &Closed, window, cx| {
                main.close_search(id, window, cx);
            })
            .detach();
            bar
        });
        bar.update(cx, |bar, cx| bar.focus(window, cx));
        cx.notify();
    }

    fn close_search(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.search = None;
            tab.view.update(cx, |view, _| view.end_search());
        }
        self.focus_active(window, cx);
        cx.notify();
    }
}
