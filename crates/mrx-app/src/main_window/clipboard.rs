//! Servers that want to copy: only with the consent of the user, and only from the tab on the
//! screen while the window is in use.

use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Window};
use mrx_core::SavedTab;
use mrx_term::Copied;

use super::MainWindow;
use crate::clipboard::from_server::Answer;
use crate::{clipboard, readable, strings};

/// The notice about a text that was too long. There is never more than one.
struct TooLong;

impl MainWindow {
    /// Call it after each change of the tab on the screen and of the active window.
    pub(super) fn watch_tabs(&self, window: &Window, cx: &mut Context<Self>) {
        let on_screen = self.on_screen().filter(|_| window.is_window_active());
        for tab in self.tabs.iter() {
            tab.watch(on_screen == Some(tab.id));
        }
        self.sync_agents(window, cx);
    }

    pub(super) fn server_has_copied(
        &mut self,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_watched = self.on_screen() == Some(id) && window.is_window_active();
        let Some(workspace) = self.stage.workspace() else {
            return;
        };
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let Some((copied, account)) = tab.take_copied().zip(tab.account.clone()) else {
            return;
        };
        if !is_watched {
            return;
        }
        match workspace.read(cx).clipboard_answer(&account) {
            Some(true) => copy(copied, window, cx),
            Some(false) => {}
            None => {
                tab.from_server.ask(copied, account, window, cx);
                cx.notify();
            }
        }
    }

    /// Of the question over the terminal, for the connection that has asked.
    pub(super) fn answer_copy(
        &mut self,
        (id, attempt): (u64, u64),
        answer: Answer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tab_in(id, attempt) else {
            return;
        };
        let is_quick = matches!(tab.origin.saved, SavedTab::Address { .. });
        let Some((copied, account)) = tab.from_server.answer(answer) else {
            return;
        };
        cx.notify();
        if answer == Answer::NotNow {
            return;
        }
        let allow = answer == Answer::Allow;
        // The window looks for a new text only from time to time.
        let is_same = tab.account.as_ref() == Some(&account);
        let newer = (allow && is_same).then(|| tab.take_copied()).flatten();
        let copied = newer.unwrap_or(copied);
        for tab in self.tabs.iter_mut() {
            tab.from_server.is_decided(&account);
        }
        if let Some(workspace) = self.stage.workspace() {
            workspace.update(cx, |workspace, cx| {
                workspace.set_clipboard(account, allow, is_quick, cx);
            });
        }
        if allow {
            copy(copied, window, cx);
        }
    }
}

fn copy(copied: Copied, window: &mut Window, cx: &mut Context<MainWindow>) {
    match copied {
        Copied::Text(text) => clipboard::copy(text, window, cx, |_, _| {}),
        Copied::TooLong => {
            let notice = readable::error(strings::TOO_LONG_TO_COPY).id::<TooLong>();
            window.push_notification(notice, cx);
        }
    }
}
