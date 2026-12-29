//! Ending a session, after a question that says what goes with it.

use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Context, Window};
use mrx_core::{NodeId, SavedSession};
use mrx_tmux::SessionKey;
use mrx_tmux::watch::Rows;

use crate::main_window::MainWindow;
use crate::question::{self, Question};
use crate::tmux::{Ending, Sessions, account, key};
use crate::visible::visible_text;
use crate::{readable, strings};

/// What goes with a session, as far as the server has told.
#[derive(Clone, Copy)]
struct AtStake {
    windows: u32,
    /// Clients of others.
    others: u32,
}

impl AtStake {
    /// None: the server does not say that the session is there.
    fn of(server: NodeId, key: &SessionKey, sessions: &Sessions) -> Option<Self> {
        let (Rows::Live(known) | Rows::NoData(known)) = sessions.rows(server) else {
            return None;
        };
        let session = known.iter().find(|session| session.key == *key)?;
        Some(Self {
            windows: session.windows,
            others: sessions.others(server, key),
        })
    }

    fn is_within(self, shown: Self) -> bool {
        self.windows <= shown.windows && self.others <= shown.others
    }
}

impl MainWindow {
    /// Only while the server says that the session is there.
    pub(in crate::main_window) fn ask_to_end(
        &mut self,
        server: NodeId,
        key: SessionKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sessions = self.stage.sessions();
        if sessions.is_some_and(|all| matches!(all.read(cx).rows(server), Rows::Live(_))) {
            self.show_end_question(server, key, false, window, cx);
        }
    }

    /// `is_again`: more is at stake than the last question has said. The key or the click that has
    /// answered that one must not answer this one.
    fn show_end_question(
        &mut self,
        server: NodeId,
        key: SessionKey,
        is_again: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(workspace), Some(sessions)) = (self.stage.workspace(), self.stage.sessions())
        else {
            return;
        };
        let node = workspace.read(cx).document.tree.get(server);
        let sessions = sessions.read(cx);
        let (Some(node), Some(shown), Some(saved)) = (
            node,
            AtStake::of(server, &key, sessions),
            sessions.saved(server, &key),
        ) else {
            return;
        };
        let server_name = visible_text(&node.name);
        let mut text = vec![strings::end_text(&server_name, shown.windows).into()];
        text.extend(strings::others_text(shown.others).map(Into::into));
        let question = Question {
            title: strings::end_question(&visible_text(&saved.name)).into(),
            text,
            names: vec![strings::session_on(&saved)],
            agree: ("end-agree", strings::END),
        };
        let main = cx.weak_entity();
        let answer = move |yes, window: &mut Window, cx: &mut App| {
            if yes {
                let _ = main.update(cx, |main, cx| {
                    main.agreed_to_end(server, &saved, shown, window, cx);
                });
            }
        };
        match is_again {
            true => question::ask_unexpected(question, window, cx, answer),
            false => question::ask(question, window, cx, answer),
        };
    }

    /// Much can have changed while the question was open.
    fn agreed_to_end(
        &mut self,
        server: NodeId,
        session: &SavedSession,
        shown: AtStake,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = key(session);
        let sessions = self.stage.sessions();
        let now = sessions.and_then(|sessions| AtStake::of(server, &key, sessions.read(cx)));
        if now.is_none_or(|now| now.is_within(shown)) {
            self.end_session(server, session, window, cx);
        } else {
            self.show_end_question(server, key, true, window, cx);
        }
    }

    fn end_session(
        &mut self,
        server: NodeId,
        session: &SavedSession,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(sessions) = self.stage.sessions().cloned() else {
            return;
        };
        let ending = sessions.update(cx, |sessions, cx| {
            sessions.end(server, &account(session), key(session), cx)
        });
        let name = visible_text(&session.name);
        cx.spawn_in(window, async move |_, cx| {
            let ending = ending.await.unwrap_or(Ending::Unknown);
            let _ = cx.update(|window, cx| {
                let notice = match ending {
                    Ending::Ended => readable::info(strings::session_is_gone(&name)),
                    Ending::NotEnded => readable::error(strings::session_not_ended(&name)),
                    Ending::Unknown => readable::error(strings::ending_unknown(&name)),
                };
                window.push_notification(notice, cx);
            });
        })
        .detach();
    }
}
