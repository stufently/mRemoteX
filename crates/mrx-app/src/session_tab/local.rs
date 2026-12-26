//! A tab with a shell of this computer.

use std::rc::Rc;

use gpui_kit::App;
use mrx_core::SavedTab;
use mrx_local::{LocalEnd, LocalShell, spawn_local};
use tokio::sync::mpsc;

use super::{SessionTab, TabState};
use crate::load_test::CountingSink;
use crate::strings;
use crate::tabs::tab_title;
use crate::terminal_view::ViewSink;

impl SessionTab {
    pub fn is_local(&self) -> bool {
        matches!(self.origin.saved, SavedTab::Local(_))
    }

    /// The shell starts as soon as the program knows where it is.
    pub fn is_looking(&self) -> bool {
        self.is_local() && matches!(self.state, TabState::Connecting)
    }

    pub fn look(&mut self) {
        self.state = TabState::Connecting;
    }

    /// Starts the shell in the place of the last one. The receiver gets its end.
    pub fn start_shell(
        &mut self,
        shell: &LocalShell,
        cx: &mut App,
    ) -> mpsc::UnboundedReceiver<LocalEnd> {
        // The task of the last shell first: its end is not about this one.
        self.events = None;
        self.program = Some(shell.program.to_string_lossy().into_owned());
        self.shared.new_screen();
        let (view, ends) = ViewSink::new(self.shared.clone());
        let sink = Box::new(CountingSink {
            view,
            traffic: self.traffic.clone(),
        });
        let size = self.measure().1;
        let handle = spawn_local(shell, size.cols, size.rows, sink);
        self.attach(Some(Rc::new(handle)), cx);
        // It can be used at once: what is typed waits for it.
        self.state = TabState::Connected;
        self.view.update(cx, |view, _| view.take_input());
        self.update_title();
        ends
    }

    /// None: the shell has gone without a word.
    pub fn on_shell_end(&mut self, end: Option<LocalEnd>, cx: &mut App) {
        if self.can_connect() {
            // The end has come already.
            return;
        }
        let (reason, line) = match end {
            Some(LocalEnd::Exited(code)) => {
                let reason = strings::shell_ended(code);
                let line = strings::start_again_line(&reason);
                (reason, line)
            }
            Some(LocalEnd::Failed(reason)) => {
                let reason = strings::shell_failed(&reason);
                let line = strings::try_again_line(&reason);
                (reason, line)
            }
            None => (
                strings::SHELL_BROKE.to_owned(),
                strings::start_again_line(strings::SHELL_BROKE),
            ),
        };
        self.end(reason.into(), &line, cx);
    }

    /// This computer has no such shell.
    pub fn on_shell_missing(&mut self, id: &str, cx: &mut App) {
        // The name can come from a file.
        let name = tab_title(&self.origin.name).unwrap_or_default();
        let reason = strings::shell_not_found(id, &name);
        let line = strings::try_again_line(&reason);
        self.end(reason.into(), &line, cx);
    }

    /// The title that a program has set. A console begins with the path of the shell, and
    /// the name says more in less room.
    pub(super) fn program_title(&self, title: &str) -> Option<String> {
        let rest = self.program.as_ref().and_then(|program| {
            let (start, rest) = title.split_at_checked(program.len())?;
            start.eq_ignore_ascii_case(program).then_some(rest)
        });
        match rest {
            Some(rest) => tab_title(&format!("{}{rest}", self.origin.name)),
            None => tab_title(title),
        }
    }
}
