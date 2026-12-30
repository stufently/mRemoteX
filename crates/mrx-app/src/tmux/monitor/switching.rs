//! Brings a pane to the front in all windows that show its session. Like every command it waits for
//! the poll that is on its way.

use gpui_kit::Context;
use mrx_core::{Account, NodeId};
use mrx_tmux::SessionKey;
use mrx_tmux::pane::{self, PaneProblem, PaneTarget};
use tokio::sync::oneshot;

use super::super::{POLL_LIMITS, new_mark};
use super::Sessions;
use super::server::{Conn, Server};

/// Without an answer it has failed.
type Done = oneshot::Sender<Result<(), PaneProblem>>;

pub struct Switch {
    key: SessionKey,
    pane: PaneTarget,
    done: Done,
}

impl Server {
    pub fn next_switch(&mut self) -> Option<(Conn, Switch)> {
        if self.asked.is_some() {
            return None;
        }
        let Some(conn) = self.best() else {
            self.switches.clear();
            return None;
        };
        Some((conn, self.switches.pop_front()?))
    }
}

impl Sessions {
    /// `account`: the login that has found the session.
    pub fn show_pane(
        &mut self,
        id: NodeId,
        account: &Account,
        key: SessionKey,
        pane: PaneTarget,
        cx: &mut Context<Self>,
    ) -> oneshot::Receiver<Result<(), PaneProblem>> {
        let (done, shown) = oneshot::channel();
        let server = self.servers.get_mut(&id);
        if let Some(server) = server.filter(|server| server.account == *account) {
            server.switches.push_back(Switch { key, pane, done });
            self.go_on(id, cx);
        }
        shown
    }

    pub(super) fn switch_now(
        &mut self,
        id: NodeId,
        conn: Conn,
        switch: Switch,
        cx: &mut Context<Self>,
    ) {
        let Some(server) = self.servers.get_mut(&id) else {
            return;
        };
        let sent = server.remote(conn).zip(new_mark()).map(|(remote, mark)| {
            let script = pane::script(&switch.key, switch.pane, &mark);
            let answer = remote.exec(script.command, script.stdin, POLL_LIMITS);
            (mark, answer)
        });
        server.command = Some(cx.spawn(async move |this, cx| {
            let shown = match sent {
                Some((mark, answer)) => match answer.await {
                    Ok(Ok(output)) => pane::read(&mark, &output.stdout, &output.stderr),
                    Ok(Err(_)) | Err(_) => Err(PaneProblem::Failed),
                },
                None => Err(PaneProblem::Failed),
            };
            let _ = switch.done.send(shown);
            let _ = this.update(cx, |this, cx| this.command_is_over(id, cx));
        }));
    }
}
