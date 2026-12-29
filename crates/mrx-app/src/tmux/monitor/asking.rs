//! One poll of a server.

use gpui_kit::Context;
use mrx_core::NodeId;
use mrx_ssh::ExecError;
use mrx_tmux::poll::{self, Found};

use super::super::{POLL_LIMITS, Unknown, new_mark, read};
use super::{Conn, Sessions, SessionsEvent};

impl Sessions {
    pub(super) fn ask(&mut self, id: NodeId, conn: Conn, cx: &mut Context<Self>) {
        let Some(server) = self.servers.get_mut(&id) else {
            return;
        };
        let Some(remote) = server.remote(conn) else {
            return;
        };
        server.watch.begun(conn, cx.background_executor().now());
        let sent = new_mark().map(|mark| {
            let script = poll::script(&mark);
            let answer = remote.exec(script.command, script.stdin, POLL_LIMITS);
            (mark, answer)
        });
        let waiting = cx.spawn(async move |this, cx| {
            let found = match sent {
                Some((mark, answer)) => read(&mark, answer.await.unwrap_or(Err(ExecError::Lost))),
                None => Err(Unknown::Command(ExecError::Lost)),
            };
            let _ = this.update(cx, |this, cx| this.answered(id, conn, found, cx));
        });
        server.asked = Some((conn, waiting));
    }

    fn answered(
        &mut self,
        id: NodeId,
        conn: Conn,
        found: Result<Found, Unknown>,
        cx: &mut Context<Self>,
    ) {
        let now = cx.background_executor().now();
        if let Some(server) = self.servers.get_mut(&id) {
            if let Ok(found) = &found {
                cx.emit(SessionsEvent::Found(id, found.clone()));
            }
            let problem = found.as_ref().err().copied();
            server.answered(conn, found, now);
            if let Some(job) = server.checked(problem) {
                self.end_now(id, conn, job, cx);
            }
            self.go_on(id, cx);
        }
    }
}
