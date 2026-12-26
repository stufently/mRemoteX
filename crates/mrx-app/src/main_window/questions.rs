//! Questions and messages about host keys, one at a time.

use std::time::Duration;

use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Context, Window};

use super::MainWindow;
use crate::host_keys::{self, Asked};

/// How often to look whether a session still waits for the answer to a question.
pub(super) const QUESTION_TICK: Duration = Duration::from_millis(200);

impl MainWindow {
    pub(super) fn ask(&mut self, asked: Asked, window: &mut Window, cx: &mut Context<Self>) {
        self.notices.ask(asked);
        self.show_notice(window, cx);
        self.question_watch = Some(cx.spawn_in(window, async move |main, cx| {
            loop {
                cx.background_executor().timer(QUESTION_TICK).await;
                let waiting = main.update_in(cx, |main, window, cx| {
                    main.notices.drop_abandoned();
                    main.show_notice(window, cx);
                    main.notices.has_questions()
                });
                if !waiting.unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// Brings the dialog in line with the first notice.
    pub(super) fn show_notice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let first = self.notices.first();
        if self.dialog.map(|(id, _)| id) == first.map(|(id, _)| id) {
            return;
        }
        if let Some((_, dialog)) = self.dialog.take() {
            window.close_dialog_by_id(dialog, cx);
        }
        if let Some((id, notice)) = first {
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
