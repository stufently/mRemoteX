//! The connection of a server only for its sessions: at most one, for the time that the tabs have
//! no room.

#[cfg(test)]
use std::rc::Rc;

use gpui_kit::Context;
use mrx_core::NodeId;

use super::super::own::OwnLine;
use super::Sessions;
use super::server::{Conn, Server};
#[cfg(test)]
use crate::terminal_view::Remote;

#[derive(Default)]
pub(super) enum Own {
    #[default]
    None,
    /// The window has not opened it yet. The number comes when it is going to.
    Asked(Option<u64>),
    LoggingIn(OwnLine),
    Ready(OwnLine),
}

/// Why it is over.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OwnEnd {
    /// There is no way in without a person: the login has failed, or needs an answer.
    NeedsPerson,
    /// It was lost, or nobody needs it any more.
    Dropped,
}

impl Sessions {
    /// The connection that was asked for gets this number as soon as its turn comes.
    pub fn own_waits(&mut self, server: NodeId, number: u64) {
        if let Some(server) = self.servers.get_mut(&server) {
            server.own_waits(number);
        }
    }

    /// The connection that was asked for. It is closed if nobody needs it any more.
    pub fn put_own(&mut self, server: NodeId, line: OwnLine) {
        if let Some(server) = self.servers.get_mut(&server) {
            server.put_own(line);
        }
    }

    /// The login of the server's own connection has worked.
    pub fn own_ready(&mut self, id: NodeId, number: u64, cx: &mut Context<Self>) {
        if let Some(server) = self.servers.get_mut(&id) {
            server.own_ready(number);
            self.go_on(id, cx);
        }
    }

    /// It was not opened (None), or has ended.
    pub fn own_over(
        &mut self,
        id: NodeId,
        number: Option<u64>,
        end: OwnEnd,
        cx: &mut Context<Self>,
    ) {
        if let Some(server) = self.servers.get_mut(&id)
            && server.own_number() == number
        {
            server.leave_own(end);
            self.go_on(id, cx);
        }
    }

    /// Another end for the connection of a test.
    #[cfg(test)]
    pub fn replace_own(&mut self, server: NodeId, remote: Rc<dyn Remote>) {
        let server = self.servers.get_mut(&server).expect("no server");
        let line = server.own_line().expect("no connection of its own");
        // What the real one still says does not count.
        line._events = gpui_kit::Task::ready(());
        std::mem::replace(&mut line.remote, remote).close();
    }

    pub fn own_number(&self, server: NodeId) -> Option<u64> {
        self.servers.get(&server)?.own_number()
    }
}

impl Server {
    /// `false`: there is one already, and it has no room either.
    pub fn may_have_own(&mut self) -> bool {
        let is_free = matches!(self.own, Own::None);
        match is_free {
            true => self.own = Own::Asked(None),
            false => self.watch.own_dropped(),
        }
        is_free
    }

    /// It will come, but other logins are before it.
    pub fn own_waits(&mut self, number: u64) {
        if let Own::Asked(known) = &mut self.own {
            *known = Some(number);
        }
    }

    pub fn put_own(&mut self, line: OwnLine) {
        if matches!(self.own, Own::Asked(number) if number == Some(line.number)) {
            self.own = Own::LoggingIn(line);
        }
    }

    #[cfg(test)]
    pub fn own_line(&mut self) -> Option<&mut OwnLine> {
        match &mut self.own {
            Own::None | Own::Asked(_) => None,
            Own::LoggingIn(line) | Own::Ready(line) => Some(line),
        }
    }

    pub fn own_number(&self) -> Option<u64> {
        match &self.own {
            Own::None => None,
            Own::Asked(number) => *number,
            Own::LoggingIn(line) | Own::Ready(line) => Some(line.number),
        }
    }

    pub fn own_ready(&mut self, number: u64) {
        self.own = match std::mem::take(&mut self.own) {
            Own::LoggingIn(line) if line.number == number => {
                self.watch.own_connected(Conn::Own(number));
                Own::Ready(line)
            }
            other => other,
        };
    }

    /// Closes it.
    pub fn leave_own(&mut self, end: OwnEnd) {
        match std::mem::take(&mut self.own) {
            Own::None => {}
            Own::Asked(_) | Own::LoggingIn(_) => match end {
                OwnEnd::NeedsPerson => self.watch.own_failed(),
                OwnEnd::Dropped => self.watch.own_dropped(),
            },
            Own::Ready(line) => self.gone(Conn::Own(line.number)),
        }
    }
}
