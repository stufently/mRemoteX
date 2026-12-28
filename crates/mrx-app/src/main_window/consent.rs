//! The question before a client of tmux starts, when the session can end with it.

use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Context, Window};

use super::MainWindow;
use crate::question::{self, Question};
use crate::strings;

impl MainWindow {
    /// Brings the question about settings of tmux in line with the tabs. It waits until nothing
    /// else is open: what the user types there must not answer it.
    pub(super) fn show_consent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((id, attempt, dialog)) = self.consent {
            if self.tab_in(id, attempt).is_some_and(|tab| tab.asks()) {
                return;
            }
            self.consent = None;
            window.close_dialog_by_id(dialog, cx);
        }
        if window.has_active_dialog(cx) {
            return;
        }
        let Some(tab) = self.tabs.iter().find(|tab| tab.asks()) else {
            return;
        };
        let (id, attempt) = (tab.id, tab.attempt);
        let host = tab.origin.host.as_ref();
        let address = host.map(strings::address).unwrap_or_default();
        let question = Question {
            title: strings::SHOW_SESSION_TITLE.into(),
            text: vec![strings::SESSION_CAN_END.into()],
            names: vec![strings::session_on(&tab.origin.name, &address)],
            agree: ("tmux-agree", strings::CONNECT),
        };
        let main = cx.weak_entity();
        let answer = move |agreed, window: &mut Window, cx: &mut App| {
            let _ = main.update(cx, |main, cx| {
                main.on_consent(id, attempt, agreed, window, cx);
            });
        };
        let dialog = question::ask(question, window, cx, answer);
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
        if let Some(tab) = self.tab_in(id, attempt) {
            tab.on_consent(agreed, cx);
        }
        self.show_questions(window, cx);
        cx.notify();
    }
}
