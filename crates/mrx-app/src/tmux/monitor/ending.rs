//! Ends a session. The command goes out once: nobody repeats it.

use gpui_kit::Context;
use mrx_core::{Account, NodeId};
use mrx_ssh::ExecError;
use mrx_tmux::SessionKey;
use mrx_tmux::end::{self, EndProblem};
use tokio::sync::oneshot;

use super::super::{POLL_LIMITS, new_mark};
use super::Sessions;
use super::server::Server;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ending {
    /// Also if it had ended before.
    Ended,
    /// The command has not run.
    NotEnded,
    Unknown,
}

pub struct Job {
    key: SessionKey,
    done: oneshot::Sender<Ending>,
}

impl Server {
    pub fn is_ending(&self) -> bool {
        self.ending.is_some()
    }

    /// Waits for the answer to a poll.
    pub fn next_job(&mut self) -> Option<Job> {
        match self.asked {
            Some(_) => None,
            None => self.jobs.pop_front(),
        }
    }
}

impl Sessions {
    /// `account`: the login that has found the session.
    pub fn end(
        &mut self,
        id: NodeId,
        account: &Account,
        key: SessionKey,
        cx: &mut Context<Self>,
    ) -> oneshot::Receiver<Ending> {
        let (done, ending) = oneshot::channel();
        let server = self.servers.get_mut(&id);
        match server.filter(|server| server.account == *account) {
            Some(server) => {
                server.jobs.push_back(Job { key, done });
                self.go_on(id, cx);
            }
            None => {
                let _ = done.send(Ending::NotEnded);
            }
        }
        ending
    }

    pub(super) fn end_now(&mut self, id: NodeId, job: Job, cx: &mut Context<Self>) {
        let Some(server) = self.servers.get_mut(&id) else {
            return;
        };
        let sent = server.best_remote().zip(new_mark()).map(|(remote, mark)| {
            let script = end::script(&job.key, &mark);
            let answer = remote.exec(script.command, script.stdin, POLL_LIMITS);
            (mark, answer)
        });
        server.ending = Some(cx.spawn(async move |this, cx| {
            let ending = match sent {
                None => Ending::NotEnded,
                Some((mark, answer)) => match answer.await.unwrap_or(Err(ExecError::Lost)) {
                    Ok(output) => match end::read(&mark, &output.stdout, &output.stderr) {
                        Ok(()) | Err(EndProblem::Gone) => Ending::Ended,
                        Err(EndProblem::Failed) => Ending::Unknown,
                    },
                    Err(ExecError::NoChannel) => Ending::NotEnded,
                    Err(ExecError::Timeout | ExecError::TooLong | ExecError::Lost) => {
                        Ending::Unknown
                    }
                },
            };
            let _ = job.done.send(ending);
            let _ = this.update(cx, |this, cx| {
                if let Some(server) = this.servers.get_mut(&id) {
                    server.ending = None;
                    this.go_on(id, cx);
                }
            });
        }));
    }
}
