//! One server: its connections, and what is known about its sessions.

use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui_kit::Task;
use mrx_core::{Account, NodeId};
use mrx_ssh::ExecError;
use mrx_tmux::SessionKey;
use mrx_tmux::poll::Found;
use mrx_tmux::watch::{PollFailure, Watch};

use super::super::own::OwnLine;
use super::super::{Client, Unknown};
use super::ending::Job;
use super::shown::{Shown, others};
use crate::terminal_view::Remote;

/// A connection to a server. Another connection of a tab is another attempt.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Conn {
    Tab { id: u64, attempt: u64 },
    Own(u64),
}

/// A connection that can run commands.
pub struct Line {
    pub conn: Conn,
    pub remote: Rc<dyn Remote>,
}

/// What the window knows of a server.
pub struct Now {
    pub server: NodeId,
    pub account: Account,
    /// The tabs that are logged in to this account and are not busy with a login or a question.
    pub tabs: Vec<Line>,
    /// What they show.
    pub open: Vec<(SessionKey, Arc<Client>)>,
}

#[derive(Default)]
enum Own {
    #[default]
    None,
    /// The window has not answered yet.
    Asked,
    LoggingIn(OwnLine),
    Ready(OwnLine),
}

pub struct Server {
    pub account: Account,
    pub watch: Watch<Conn>,
    tabs: Vec<Line>,
    own: Own,
    pub(super) open: Vec<(SessionKey, Arc<Client>)>,
    pub asked: Option<(Conn, Task<()>)>,
    pub timer: Option<Task<()>>,
    /// The last one with sessions in its answer.
    good: Option<Conn>,
    pub(super) problem: Option<Unknown>,
    pub(super) others: BTreeMap<SessionKey, u32>,
    pub(super) jobs: VecDeque<Job>,
    pub(super) ending: Option<Task<()>>,
    pub shown: Shown,
}

impl Server {
    pub fn new(account: Account) -> Self {
        Self {
            account,
            watch: Watch::default(),
            tabs: Vec::new(),
            own: Own::None,
            open: Vec::new(),
            asked: None,
            timer: None,
            good: None,
            problem: None,
            others: BTreeMap::new(),
            jobs: VecDeque::new(),
            ending: None,
            shown: Shown::default(),
        }
    }

    pub fn sync(&mut self, tabs: Vec<Line>, open: Vec<(SessionKey, Arc<Client>)>) {
        for line in &tabs {
            self.watch.connected(line.conn);
        }
        let old = std::mem::replace(&mut self.tabs, tabs);
        for line in old {
            if self.remote(line.conn).is_none() {
                self.gone(line.conn);
            }
        }
        self.open = open;
        // It is there only for the tabs.
        if self.tabs.is_empty() {
            self.leave_own();
        }
    }

    fn gone(&mut self, conn: Conn) {
        self.watch.gone(conn);
        self.asked.take_if(|(asked, _)| *asked == conn);
    }

    pub fn remote(&self, conn: Conn) -> Option<Rc<dyn Remote>> {
        if let Own::Ready(line) = &self.own
            && conn == Conn::Own(line.number)
        {
            return Some(line.remote.clone());
        }
        let line = self.tabs.iter().find(|line| line.conn == conn);
        line.map(|line| line.remote.clone())
    }

    /// The connection that is most likely to run a command.
    pub fn best_remote(&self) -> Option<Rc<dyn Remote>> {
        let good = self.good.and_then(|conn| self.remote(conn));
        good.or_else(|| self.tabs.first().map(|line| line.remote.clone()))
    }

    /// `false`: there is one already, and it has no room either.
    pub fn may_have_own(&mut self) -> bool {
        let is_free = matches!(self.own, Own::None);
        match is_free {
            true => self.own = Own::Asked,
            false => self.watch.own_failed(),
        }
        is_free
    }

    pub fn put_own(&mut self, line: OwnLine) {
        if matches!(self.own, Own::Asked) {
            self.own = Own::LoggingIn(line);
        }
    }

    #[cfg(test)]
    pub fn own_line(&mut self) -> Option<&mut OwnLine> {
        match &mut self.own {
            Own::None | Own::Asked => None,
            Own::LoggingIn(line) | Own::Ready(line) => Some(line),
        }
    }

    pub fn own_number(&self) -> Option<u64> {
        match &self.own {
            Own::None | Own::Asked => None,
            Own::LoggingIn(line) | Own::Ready(line) => Some(line.number),
        }
    }

    pub fn own_ready(&mut self, number: u64) {
        self.own = match std::mem::take(&mut self.own) {
            Own::LoggingIn(line) if line.number == number => {
                self.watch.connected(Conn::Own(number));
                Own::Ready(line)
            }
            other => other,
        };
    }

    /// Closes it.
    pub fn leave_own(&mut self) {
        match std::mem::take(&mut self.own) {
            Own::None => {}
            Own::Asked | Own::LoggingIn(_) => self.watch.own_failed(),
            Own::Ready(line) => self.gone(Conn::Own(line.number)),
        }
    }

    pub fn answered(&mut self, conn: Conn, found: Result<Found, Unknown>, now: Instant) {
        self.asked = None;
        self.problem = found.as_ref().err().copied();
        if let Ok(found) = &found {
            self.good = Some(conn);
            self.others = others(found, &self.open);
        }
        let found = found.map_err(|unknown| match unknown {
            Unknown::Command(ExecError::NoChannel) => PollFailure::NoChannel,
            Unknown::Command(ExecError::Timeout | ExecError::TooLong | ExecError::Lost) => {
                PollFailure::Failed
            }
            Unknown::Answer(problem) => PollFailure::Problem(problem),
        });
        self.watch.answered(conn, found, now);
    }
}
