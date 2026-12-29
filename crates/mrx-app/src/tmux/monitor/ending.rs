//! Ends a session. Much can have changed since the user has read what goes with it, so the server is
//! asked once more just before. The command goes out once: nobody repeats it.

use gpui_kit::Context;
use mrx_core::{Account, NodeId};
use mrx_ssh::ExecError;
use mrx_tmux::SessionKey;
use mrx_tmux::end::{self, EndProblem};
use tokio::sync::oneshot;

use super::super::{POLL_LIMITS, Unknown, new_mark};
use super::server::{Conn, Server};
use super::{AtStake, Sessions};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ending {
    /// Also if it had ended before.
    Ended,
    /// The command has not run.
    NotEnded,
    /// The same: the server did not say what would go with the session now.
    NoAnswer,
    /// The same: more would go with it than the user has agreed to.
    More,
    Unknown,
}

pub struct Job {
    key: SessionKey,
    agreed: AtStake,
    /// The poll that has begun after the consent is on its way.
    is_checking: bool,
    done: oneshot::Sender<Ending>,
}

impl Server {
    pub fn is_ending(&self) -> bool {
        self.ending.is_some()
    }

    /// The connection for the poll of the next session that is to end. What was asked before the
    /// consent does not count, so this waits for that answer.
    pub fn next_check(&mut self) -> Option<Conn> {
        if self.asked.is_some() {
            return None;
        }
        // The connection has gone with the answer.
        if self.jobs.front().is_some_and(|job| job.is_checking) {
            self.finish_first(Ending::NoAnswer);
        }
        let Some(conn) = self.best() else {
            self.drop_jobs();
            return None;
        };
        self.jobs.front_mut()?.is_checking = true;
        Some(conn)
    }

    /// After the answer to a poll. Gives the session that can end now.
    pub fn checked(&mut self, problem: Option<Unknown>) -> Option<Job> {
        let job = self.jobs.front().filter(|job| job.is_checking)?;
        let ending = match (problem, self.at_stake(&job.key)) {
            (Some(Unknown::Command(ExecError::NoChannel)), _) => Ending::NotEnded,
            (Some(_), _) => Ending::NoAnswer,
            (None, None) => Ending::Ended,
            (None, Some(now)) if now.is_within(job.agreed) => return self.jobs.pop_front(),
            (None, Some(_)) => Ending::More,
        };
        self.finish_first(ending);
        None
    }

    fn finish_first(&mut self, ending: Ending) {
        if let Some(job) = self.jobs.pop_front() {
            let _ = job.done.send(ending);
        }
    }

    /// Nothing can run their commands.
    pub fn drop_jobs(&mut self) {
        for job in self.jobs.drain(..) {
            let _ = job.done.send(Ending::NotEnded);
        }
    }
}

impl Sessions {
    /// `account`: the login that has found the session. `agreed`: what the user knows to go with it.
    pub fn end(
        &mut self,
        id: NodeId,
        account: &Account,
        key: SessionKey,
        agreed: AtStake,
        cx: &mut Context<Self>,
    ) -> oneshot::Receiver<Ending> {
        let (done, ending) = oneshot::channel();
        let server = self.servers.get_mut(&id);
        match server.filter(|server| server.account == *account) {
            Some(server) => {
                server.jobs.push_back(Job {
                    key,
                    agreed,
                    is_checking: false,
                    done,
                });
                self.go_on(id, cx);
            }
            None => {
                let _ = done.send(Ending::NotEnded);
            }
        }
        ending
    }

    pub(super) fn end_now(&mut self, id: NodeId, conn: Conn, job: Job, cx: &mut Context<Self>) {
        let Some(server) = self.servers.get_mut(&id) else {
            return;
        };
        let sent = server.remote(conn).zip(new_mark()).map(|(remote, mark)| {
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
