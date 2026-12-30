//! Runs a script that has nothing to do with the sessions, such as the one that looks for agents.
//! Like every command it waits for the poll that is on its way, and the next poll waits for it.

use gpui_kit::Context;
use mrx_core::{Account, NodeId};
use mrx_ssh::{ExecError, ExecLimits};
use mrx_tmux::Script;
use tokio::sync::oneshot;
use zeroize::Zeroizing;

use super::Sessions;
use super::server::{Conn, Server};

/// What the script has printed. It can have secrets of the person, so it is wiped.
pub type Printed = Result<Zeroizing<Vec<u8>>, ExecError>;

pub struct Run {
    script: Script,
    limits: ExecLimits,
    done: oneshot::Sender<Printed>,
}

impl Server {
    pub fn next_run(&mut self) -> Option<(Conn, Run)> {
        if self.asked.is_some() {
            return None;
        }
        // Nobody waits for these any more.
        self.runs.retain(|run| !run.done.is_closed());
        let Some(conn) = self.best() else {
            self.drop_runs();
            return None;
        };
        Some((conn, self.runs.pop_front()?))
    }

    /// Nothing can run them.
    pub fn drop_runs(&mut self) {
        for run in self.runs.drain(..) {
            let _ = run.done.send(Err(ExecError::NoChannel));
        }
    }
}

impl Sessions {
    /// Whether the server has a connection that can run a command.
    pub fn can_run(&self, id: NodeId) -> bool {
        let server = self.servers.get(&id);
        server.is_some_and(|server| server.best().is_some())
    }

    /// `account`: the login that the script is for. `NoChannel` alone says that it has not run. A
    /// receiver without a sender is the same as `Lost`.
    pub fn run(
        &mut self,
        id: NodeId,
        account: &Account,
        script: Script,
        limits: ExecLimits,
        cx: &mut Context<Self>,
    ) -> oneshot::Receiver<Printed> {
        let (done, printed) = oneshot::channel();
        let server = self.servers.get_mut(&id);
        match server.filter(|server| server.account == *account) {
            Some(server) => {
                server.runs.push_back(Run {
                    script,
                    limits,
                    done,
                });
                self.go_on(id, cx);
            }
            None => {
                let _ = done.send(Err(ExecError::NoChannel));
            }
        }
        printed
    }

    pub(super) fn run_now(&mut self, id: NodeId, conn: Conn, run: Run, cx: &mut Context<Self>) {
        let Some(server) = self.servers.get_mut(&id) else {
            return;
        };
        let Run {
            script,
            limits,
            done,
        } = run;
        let answer = server
            .remote(conn)
            .map(|remote| remote.exec(script.command, script.stdin, limits));
        server.command = Some(cx.spawn(async move |this, cx| {
            let printed = match answer {
                Some(answer) => answer.await.unwrap_or(Err(ExecError::Lost)),
                None => Err(ExecError::NoChannel),
            };
            let printed = printed.map(|output| {
                let _errors = Zeroizing::new(output.stderr);
                Zeroizing::new(output.stdout)
            });
            let _ = done.send(printed);
            let _ = this.update(cx, |this, cx| this.command_is_over(id, cx));
        }));
    }
}
