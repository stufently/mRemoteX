//! A client of tmux in the terminal.

use std::time::Instant;

use mrx_ssh::{Program, SessionEvent};
use mrx_tmux::SessionKey;
use mrx_tmux::attach::{self, FirstLine};

use super::common::PATIENCE;
use super::stand::{Stand, mark};

impl Stand {
    /// Starts a client in the terminal. Gives its process.
    pub async fn attach(&mut self, key: &SessionKey) -> u32 {
        let mark = mark();
        let command = attach::command(key, &self.server.version, &mark);
        self.session.handle.start(Program::Command(command));
        self.session.connected().await;
        let mut line = FirstLine::new(&mark);
        loop {
            if let Some((pid, _)) = line.feed(&self.session.some_output().await) {
                return pid.expect("the first line");
            }
        }
    }

    /// Waits until the client is in the session, or fails.
    pub async fn attached(&mut self, key: &SessionKey) -> u32 {
        let pid = self.attach(key).await;
        let start = Instant::now();
        while start.elapsed() < PATIENCE {
            let clients = self.poll().await.clients;
            if clients.is_some_and(|clients| clients.contains(&(pid, key.id))) {
                return pid;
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
