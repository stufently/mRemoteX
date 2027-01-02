//! Tabs with shells of this computer. They are not in the tree.

use std::time::Instant;

use gpui_kit::{Context, Window};
use mrx_core::SavedTab;
use mrx_local::LocalEnd;

use super::MainWindow;
use super::listen::listen;
use crate::session_tab::Origin;
use crate::strings;
use crate::visible::visible_text;

impl MainWindow {
    /// `id` can come from a file. It only chooses from the shells of this computer.
    pub(super) fn shell_origin(&self, id: &str, cx: &Context<Self>) -> Origin {
        let shell = self.shells.read(cx).get(id);
        Origin {
            saved: SavedTab::Local(id.to_owned()),
            name: shell.map_or_else(|| visible_text(id), strings::shell_name),
            host: None,
        }
    }

    /// From the menu "+", every time in a new tab.
    pub(super) fn open_shell(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.add_tab(self.shell_origin(id, cx), window, cx);
        self.start_shell(tab, window, cx);
        self.show_new_tab(window, cx);
    }

    /// The only place where a local shell starts. A shell that is not known is looked for.
    pub(super) fn start_shell(&mut self, tab: u64, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.tabs.iter_mut().find(|other| other.id == tab);
        let Some(tab) = tab.filter(|tab| tab.can_connect() || tab.is_looking()) else {
            return;
        };
        let SavedTab::Local(id) = &tab.origin.saved else {
            return;
        };
        cx.notify();
        let Some(shell) = self.shells.read(cx).get(id).cloned() else {
            tab.look();
            self.shells.update(cx, |shells, cx| shells.look(cx));
            return;
        };
        let ends = tab.start_shell(&shell, cx);
        tab.events = Some(listen(ends, tab.id, Self::on_shell_end, window, cx));
        self.update_alerts(window, cx);
    }

    /// A search is over: tabs get their names, and those that wait for it their shells.
    pub(super) fn shells_found(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut found = Vec::new();
        for tab in self.tabs.iter_mut() {
            let SavedTab::Local(id) = &tab.origin.saved else {
                continue;
            };
            let id = id.clone();
            match self.shells.read(cx).get(&id) {
                Some(shell) => {
                    tab.origin.name = strings::shell_name(shell);
                    tab.update_title();
                    found.extend(tab.is_looking().then_some(tab.id));
                }
                None if tab.is_looking() => tab.on_shell_missing(&id, cx),
                None => {}
            }
        }
        for tab in found {
            self.start_shell(tab, window, cx);
        }
        cx.notify();
    }

    /// `None` means that nothing more comes from the shell.
    pub(super) fn on_shell_end(
        &mut self,
        id: u64,
        end: Option<LocalEnd>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        tab.on_shell_end(end, cx);
        tab.update_title();
        if let Some(flood) = &mut self.flood {
            flood.tab_ended(id, Instant::now());
        }
        cx.notify();
    }
}
