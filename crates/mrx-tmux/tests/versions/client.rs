//! A client of tmux in the terminal.

use std::time::Instant;

use mrx_ssh::{Program, SessionEvent};
use mrx_tmux::attach::{self, FirstLine};
use mrx_tmux::pane::PaneTarget;
use mrx_tmux::poll::Found;
use mrx_tmux::{SessionKey, Version};

use super::common::{PATIENCE, TestSession};
use super::stand::{Stand, mark};

/// Starts a client in the terminal of this connection. Gives its process.
pub async fn attach(
    session: &mut TestSession,
    key: &SessionKey,
    pane: Option<PaneTarget>,
    version: &Version,
) -> u32 {
    let mark = mark();
    let command = attach::command(key, pane, version, &mark);
    session.handle.start(Program::Command(command));
    session.connected().await;
    let mut line = FirstLine::new(&mark);
    loop {
        if let Some((pid, _)) = line.feed(&session.some_output().await) {
            return pid.expect("the first line");
        }
    }
}

/// The process and the session of each client.
pub fn shown(found: &Found) -> Option<Vec<(u32, u32)>> {
    let clients = found.clients.as_ref()?.iter();
    Some(clients.map(|client| (client.pid, client.session)).collect())
}

impl Stand {
    pub async fn attach(&mut self, key: &SessionKey) -> u32 {
        attach(&mut self.session, key, None, &self.server.version).await
    }

    /// Waits until the client is in the session, or fails.
    pub async fn attached(&mut self, key: &SessionKey) -> u32 {
        let pid = self.attach(key).await;
        self.arrives(pid, key).await;
        pid
    }

    pub async fn arrives(&self, pid: u32, key: &SessionKey) {
        let start = Instant::now();
        while start.elapsed() < PATIENCE {
            let clients = shown(&self.poll().await);
            if clients.is_some_and(|clients| clients.contains(&(pid, key.id))) {
                return;
            }
        }
        panic!("tmux 3.{}: no client", self.server.version.minor);
    }

    /// Waits for the end of the client.
    pub async fn exited(&mut self) -> Option<u32> {
        match self.session.event().await {
            SessionEvent::Exited { exit_status } => exit_status,
            event => panic!("{event:?}"),
        }
    }

    /// Ctrl+B and d, the keys of tmux.
    pub async fn detach(&mut self) {
        self.session.handle.send(b"\x02d".to_vec());
        assert_eq!(self.exited().await, Some(0));
    }
}
