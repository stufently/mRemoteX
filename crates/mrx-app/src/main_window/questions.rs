//! Questions and messages about host keys, one at a time, and the watch over all questions.

use std::time::{Duration, Instant};

use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Context, SharedString, Task, Window};
use tokio::sync::mpsc::UnboundedReceiver;

use super::MainWindow;
use super::tmux::Begins;
use crate::host_keys::{self, Asked};
use crate::session_tab::SessionTab;
use crate::strings;

/// How often to look whether a session still waits for the answer to a question.
pub(super) const QUESTION_TICK: Duration = Duration::from_millis(200);

/// Gives the window what the sessions ask.
pub(super) fn listen<T: 'static>(
    mut asked: UnboundedReceiver<T>,
    ask: fn(&mut MainWindow, T, &mut Window, &mut Context<MainWindow>),
    window: &Window,
    cx: &Context<MainWindow>,
) -> Task<()> {
    cx.spawn_in(window, async move |main, cx| {
        while let Some(asked) = asked.recv().await {
            let shown = main.update_in(cx, |main, window, cx| ask(main, asked, window, cx));
            if shown.is_err() {
                break;
            }
        }
    })
}

impl MainWindow {
    pub(super) fn ask(&mut self, asked: Asked, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.tabs.iter().find(|tab| Some(tab.id) == asked.tab);
        // Otherwise the tab is closed, and nobody waits.
        if asked.tab.is_none() || tab.is_some() {
            let from = tab.and_then(SessionTab::comes_alone);
            self.notices.ask(asked, from);
            self.show_questions(window, cx);
        }
    }

    pub(super) fn on_screen(&self) -> Option<u64> {
        self.tabs.active_tab().map(|tab| tab.id)
    }

    /// A question of a tab that connects by itself waits until the tab is on the screen: it would
    /// take the keyboard from another one.
    pub(super) fn may_ask(&self, tab: &SessionTab) -> bool {
        tab.begins() == Begins::ByPerson || self.on_screen() == Some(tab.id)
    }

    /// Whether the tab connects by itself and has a question, shown or not.
    pub(super) fn waits_for_answer(&self, tab: &SessionTab) -> bool {
        let login = tab.login.as_ref().map(|login| login.prompt.login);
        let asks = self.logins.next(|other| Some(other) == login).is_some();
        tab.begins() == Begins::Alone && (asks || tab.asks().is_some() || self.notices.asks(tab.id))
    }

    /// The line over the terminal.
    pub(super) fn state_text(&self, tab: &SessionTab, now: Instant) -> SharedString {
        match self.waits_for_answer(tab) {
            true => strings::WAITING_FOR_ANSWER.into(),
            false => tab.state_text(now),
        }
    }

    /// Call it after each change of the questions and of the tab on the screen.
    pub(super) fn show_questions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_notice(window, cx);
        self.show_login(window, cx);
        // It can have made room.
        self.show_notice(window, cx);
        self.close_choice(window, cx);
        self.show_consent(window, cx);
        if self.is_held_up_by().is_some() {
            self.sync_sessions(window, cx);
        }
        if self.focus_waits && !window.has_active_dialog(cx) {
            self.focus_active(window, cx);
        }
        if self.question_watch.is_none() && self.has_questions() {
            self.calm.look(window, cx);
            self.watch_questions(window, cx);
        }
    }

    fn has_questions(&self) -> bool {
        let is_late = self.dialog.is_none() && self.notices.next(self.on_screen()).is_some();
        let mut tabs = self.tabs.iter();
        let asks = tabs.any(|tab| tab.asks().is_some() || tab.wants_window() || tab.is_choosing());
        is_late || asks || self.notices.has_questions() || !self.logins.is_empty()
    }

    /// Closes the questions that nobody waits for any more, and shows the next one when
    /// another dialog has gone.
    fn watch_questions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.question_watch = Some(cx.spawn_in(window, async move |main, cx| {
            loop {
                cx.background_executor().timer(QUESTION_TICK).await;
                let waiting = main.update_in(cx, Self::check_questions);
                if !waiting.unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// Only this shows what comes by itself. Whether something still waits.
    pub(super) fn check_questions(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.notices.drop_abandoned();
        self.logins.drop_abandoned();
        self.drop_old_choices(window, cx);
        self.show_questions(window, cx);
        if self.calm.look(window, cx) {
            self.show_refused(window, cx);
            self.show_choice(window, cx);
        }
        let waiting = self.has_questions();
        if !waiting {
            self.question_watch = None;
        }
        waiting
    }

    /// Brings the dialog in line with the notices. It does not come over the question of a
    /// login: what the user types there would go into it.
    fn show_notice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if (self.dialog.as_ref()).is_some_and(|(id, _)| self.notices.has(*id)) {
            return;
        }
        let next = self.notices.next(self.on_screen());
        if let Some((_, dialog)) = self.dialog.take() {
            // Nobody has answered it, and a key can be on its way.
            dialog.close(window, cx);
            let is_last = next.is_none() && self.next_login().is_none();
            if is_last && !window.has_active_dialog(cx) {
                window.blur(cx);
            }
        }
        if let Some((id, notice)) = next
            && self.login_dialog.is_none()
        {
            let main = cx.weak_entity();
            let answer = move |trusted, window: &mut Window, cx: &mut App| {
                let _ = main.update(cx, |main, cx| {
                    main.answered(id, trusted, window, cx);
                });
            };
            let dialog = host_keys::open_dialog(notice, window, cx, answer);
            self.dialog = Some((id, dialog));
        }
    }
}
