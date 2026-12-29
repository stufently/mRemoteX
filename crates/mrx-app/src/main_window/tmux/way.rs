//! A person looks at a tab that waits for its turn, and a question that nobody sees is before it.

use gpui_kit::Context;

use crate::logins::Who;
use crate::main_window::MainWindow;
use crate::strings;

impl MainWindow {
    /// The tab in the background whose question holds up the one on the screen.
    pub(in crate::main_window) fn is_held_up_by(&self) -> Option<u64> {
        // An open question gets its answer first: what is typed there is for that login.
        if self.login_dialog.is_some() || self.dialog.is_some() {
            return None;
        }
        let before = self
            .logins
            .refusals
            .queue
            .before(&Who::Tab(self.on_screen()?));
        let mut tabs = self.tabs.iter();
        let asks =
            tabs.find(|tab| before.contains(&Who::Tab(tab.id)) && self.waits_for_answer(tab));
        asks.map(|tab| tab.id)
    }

    /// That tab ends its login, and the one on the screen is next. No answer was on its way, so no
    /// server has refused anything.
    pub(super) fn make_way(&mut self, cx: &mut Context<Self>) {
        let Some((hidden, next)) = self.is_held_up_by().zip(self.on_screen()) else {
            return;
        };
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == hidden) else {
            return;
        };
        if let Some(login) = &tab.login {
            self.logins.end(login.prompt.login);
        }
        self.notices.forget(hidden);
        // What this connection still says is not about the next one.
        tab.events = None;
        tab.end(strings::NOT_CONNECTED_YET.into(), strings::FAILED_LINE, cx);
        let queue = &mut self.logins.refusals.queue;
        queue.give_way(&Who::Tab(hidden), &Who::Tab(next));
        self.wait_for_turn(hidden);
        cx.notify();
    }
}
