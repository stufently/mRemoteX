//! A server whose sessions are in the tree, for the tests.

use super::super::super::stage::Stage;
use super::*;
use crate::agents::Agents;
use crate::logins::{Verdict, Who};
use crate::tmux::Sessions;

/// From one poll to the next.
pub const PAUSE: Duration = Duration::from_secs(3);

impl Fixture {
    /// A new tab of the server with its shell. Its connection is this one.
    pub fn shell(&self, id: NodeId, cx: &mut TestAppContext) -> Wire {
        self.open_server(id, cx);
        let index = self.tabs(cx) - 1;
        let wire = self.wire(index, cx);
        self.event(index, SessionEvent::Connected, cx);
        wire
    }

    /// A new tab with the session, up to its running client with this process.
    pub fn client(
        &self,
        name: &str,
        pid: u32,
        tmux: &Tmux,
        cx: &mut TestAppContext,
    ) -> (usize, Wire) {
        self.double_click_row(name, cx);
        let index = self.tabs(cx) - 1;
        let wire = self.wire(index, cx);
        self.event(index, SessionEvent::LoggedIn, cx);
        wire.find(tmux, cx);
        self.update(cx, |main, _, _| {
            let tab = main.tabs.iter().nth(index).unwrap();
            tab.shows_client(pid);
        });
        self.event(index, SessionEvent::Connected, cx);
        (index, wire)
    }

    pub fn wait(&self, time: Duration, cx: &mut TestAppContext) {
        cx.executor().advance_clock(time);
        cx.run_until_parked();
    }

    pub fn close_tab(&self, index: usize, cx: &mut TestAppContext) {
        self.update(cx, |main, window, cx| main.close_tab(index, window, cx));
    }

    pub fn sessions(&self, cx: &TestAppContext) -> Entity<Sessions> {
        self.main.read_with(cx, |main, _| match &main.stage {
            Stage::Open { side, .. } => side.sessions.clone(),
            Stage::Starting(_) => panic!("the data is not open"),
        })
    }

    pub fn agents(&self, cx: &TestAppContext) -> Entity<Agents> {
        self.main
            .read_with(cx, |main, _| main.stage.agents().unwrap().clone())
    }

    /// What the connection only for the sessions says.
    pub fn own_event(&self, id: NodeId, event: SessionEvent, cx: &mut TestAppContext) {
        let sessions = self.sessions(cx);
        let number = sessions.read_with(cx, |sessions, _| sessions.own_number(id));
        self.update(cx, |main, window, cx| {
            main.on_own_event(id, number.unwrap(), Some(event), window, cx);
        });
    }

    /// What that connection notes about its password.
    pub fn own_verdict(&self, id: NodeId, cx: &TestAppContext) -> Verdict {
        let sessions = self.sessions(cx);
        let number = sessions.read_with(cx, |sessions, _| sessions.own_number(id));
        self.main.read_with(cx, |main, _| {
            main.logins.refusals.verdict(Who::Own(number.unwrap()))
        })
    }

    /// The same of the login of a tab.
    pub fn tab_verdict(&self, index: usize, cx: &TestAppContext) -> Verdict {
        self.main.read_with(cx, |main, _| {
            let tab = main.tabs.iter().nth(index).unwrap();
            tab.login.as_ref().unwrap().prompt.verdict.clone()
        })
    }

    /// Takes the place of that connection.
    pub fn own_wire(&self, id: NodeId, cx: &mut TestAppContext) -> Wire {
        let wire = Wire::default();
        let sessions = self.sessions(cx);
        sessions.update(cx, |sessions, _| {
            sessions.replace_own(id, Rc::new(wire.clone()));
        });
        wire
    }
}

/// The server "web-01" with one tab, after the first answer.
pub async fn listed(tmux: &Tmux, cx: &mut TestAppContext) -> (Fixture, NodeId, TcpListener, Wire) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    let wire = fixture.shell(id, cx);
    wire.find(tmux, cx);
    (fixture, id, server, wire)
}
