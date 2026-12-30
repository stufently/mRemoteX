//! The question before a client of tmux starts, when the session can end with it or others see what
//! it changes.

use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Context, Window};
use mrx_core::SavedTab;

use super::MainWindow;
use crate::question::{self, Question};
use crate::strings;

impl MainWindow {
    /// Brings the question before a client starts in line with the tabs. It waits until nothing
    /// else is open: what the user types there must not answer it.
    pub(super) fn show_consent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((id, attempt, _)) = &self.consent {
            let tab = self.tab_in(*id, *attempt);
            if tab.is_some_and(|tab| tab.asks().is_some()) {
                return;
            }
        }
        if let Some((_, _, dialog)) = self.consent.take() {
            dialog.close(window, cx);
        }
        if window.has_active_dialog(cx) {
            return;
        }
        let mut tabs = self.tabs.iter().filter(|tab| self.may_ask(tab));
        let Some((tab, texts)) = tabs.find_map(|tab| Some((tab, tab.asks()?))) else {
            return;
        };
        let SavedTab::Tmux { session, .. } = &tab.origin.saved else {
            return;
        };
        let (id, attempt) = (tab.id, tab.attempt);
        let question = Question {
            title: strings::SHOW_SESSION_TITLE.into(),
            text: texts.into_iter().map(Into::into).collect(),
            names: vec![strings::session_on(session)],
            agree: ("tmux-agree", strings::CONNECT),
        };
        let main = cx.weak_entity();
        let answer = move |agreed, window: &mut Window, cx: &mut App| {
            let _ = main.update(cx, |main, cx| {
                main.on_consent(id, attempt, agreed, window, cx);
            });
        };
        let dialog = question::ask_unexpected(question, window, cx, answer);
        self.consent = Some((id, attempt, dialog));
    }

    fn on_consent(
        &mut self,
        id: u64,
        attempt: u64,
        agreed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.consent
            .take_if(|(tab, shown, _)| (*tab, *shown) == (id, attempt));
        let tab = self.tab_in(id, attempt);
        if tab.is_some_and(|tab| tab.on_consent(agreed, cx)) {
            self.look_for_session(id, window, cx);
        }
        self.sync_sessions(window, cx);
        self.show_questions(window, cx);
        cx.notify();
    }
}
