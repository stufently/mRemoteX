//! Ending a session, after a question that says what goes with it.

use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Context, Window};
use mrx_core::{NodeId, SavedSession};
use mrx_tmux::SessionKey;
use mrx_tmux::watch::Rows;

use crate::main_window::MainWindow;
use crate::question::{self, Question};
use crate::tmux::{Ending, account, key};
use crate::visible::visible_text;
use crate::{readable, strings};

impl MainWindow {
    /// Only while the server says that the session is there.
    pub(in crate::main_window) fn ask_to_end(
        &mut self,
        server: NodeId,
        key: SessionKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(workspace), Some(sessions)) = (self.stage.workspace(), self.stage.sessions())
        else {
            return;
        };
        let node = workspace.read(cx).document.tree.get(server);
        let sessions = sessions.read(cx);
        let Rows::Live(live) = sessions.rows(server) else {
            return;
        };
        let session = live.iter().find(|session| session.key == key);
        let (Some(node), Some(session), Some(saved)) =
            (node, session, sessions.saved(server, &key))
        else {
            return;
        };
        let server_name = visible_text(&node.name);
        let mut text = vec![strings::end_text(&server_name, session.windows).into()];
        let others = strings::others_text(sessions.others(server, &key));
        text.extend(others.map(Into::into));
        let question = Question {
            title: strings::end_question(&visible_text(&session.name)).into(),
            text,
            names: vec![strings::session_on(&saved)],
            agree: ("end-agree", strings::END),
        };
        let main = cx.weak_entity();
        question::ask(
            question,
            window,
            cx,
            move |yes, window: &mut Window, cx: &mut App| {
                if yes {
                    let _ =
                        main.update(cx, |main, cx| main.end_session(server, &saved, window, cx));
                }
            },
        );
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
