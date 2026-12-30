//! What the session says, and its end.

use gpui_kit::{App, SharedString};
use mrx_ssh::{SessionEvent, SshError};

use super::{SessionTab, TabState};
use crate::strings;
use crate::tmux::TmuxTab;

impl SessionTab {
    /// The session has gone. Normally it has said why.
    pub fn on_silence(&mut self, cx: &mut App) {
        if !self.can_connect() {
            self.end(strings::SESSION_BROKE.into(), strings::CLOSED_LINE, cx);
        }
    }

    pub fn end(&mut self, reason: SharedString, line: &str, cx: &mut App) {
        // Whatever has ended it: this counts more, and nothing may offer to try it again.
        let is_unknown = self.tmux.as_mut().is_some_and(TmuxTab::loses_creation);
        let (reason, line) = match is_unknown {
            true => (
                strings::CREATION_UNKNOWN.into(),
                strings::CREATION_UNKNOWN_LINE,
            ),
            false => (reason, line),
        };
        self.state = TabState::Ended(reason);
        self.login = None;
        (self.choosing, self.command) = (None, None);
        if let Some(tmux) = &mut self.tmux {
            tmux.end(cx.background_executor().now());
        }
        self.shared.write_line(line);
        self.forget_agent();
        self.attach(None, cx);
    }

    /// Whether this ends a login, which has also checked the key of the server. It comes once for
    /// each connection; what a tab of tmux hears later says nothing about the key.
    pub fn is_login(&self, event: Option<&SessionEvent>) -> bool {
        match event {
            Some(SessionEvent::LoggedIn) => true,
            // After a choice the login was before.
            Some(SessionEvent::Connected) => self.tmux.is_none() && self.login.is_some(),
            _ => false,
        }
    }

    /// Notes what has happened. Gives the old and the new fingerprint if the
    /// server has another key than before.
    pub fn on_event(&mut self, event: SessionEvent, cx: &mut App) -> Option<(String, String)> {
        if self.can_connect() {
            // The end has come already.
            return None;
        }
        let (reason, line) = match &event {
            SessionEvent::Connected => {
                self.state = TabState::Connected;
                if let Some(tmux) = &mut self.tmux {
                    tmux.was_shown = true;
                }
                self.view.update(cx, |view, _| view.take_input());
                if let Some(command) = self.command.take() {
                    self.send(&typed_line(&command));
                }
                return None;
            }
            // Both only with `Begin::Wait`, for tmux or for a choice. The window goes on.
            SessionEvent::LoggedIn => return None,
            SessionEvent::Exited { .. } => {
                self.state = TabState::Connecting;
                // The connection stays, but nothing takes input.
                let session = self.session.clone();
                self.view.update(cx, |view, cx| view.attach(session, cx));
                return None;
            }
            SessionEvent::Closed {
                exit_status: None | Some(0),
            } => (strings::CONNECTION_CLOSED.to_owned(), strings::CLOSED_LINE),
            SessionEvent::Closed {
                exit_status: Some(status),
            } => (strings::shell_exited(*status), strings::CLOSED_LINE),
            SessionEvent::Failed(SshError::ConnectionLost) if self.tmux.is_some() => {
                (strings::LOST.to_owned(), strings::LOST_LINE)
            }
            SessionEvent::Failed(error @ SshError::ConnectionLost) => {
                (strings::session_failed(error), strings::LOST_LINE)
            }
            SessionEvent::Failed(error) if self.is_connected() => {
                (strings::session_failed(error), strings::CLOSED_LINE)
            }
            SessionEvent::Failed(error) => (strings::session_failed(error), strings::FAILED_LINE),
        };
        if self.tmux.is_some() && matches!(event, SessionEvent::Failed(_)) {
            self.shared.keep_picture();
        }
        if let SessionEvent::Failed(SshError::HostKeyChanged { old, new }) = event {
            self.changed_key = Some((old, new));
        }
        self.end(reason.into(), line, cx);
        self.changed_key.clone()
    }
}

/// As if somebody had typed it and pressed Enter. Keys such as Ctrl+C are no part of a command.
fn typed_line(command: &str) -> String {
    let lines = command.lines();
    let lines = lines.map(|line| line.replace(|c: char| c.is_control() && c != '\t', ""));
    lines.map(|line| line + "\r").collect()
}
