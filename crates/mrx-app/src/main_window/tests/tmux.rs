//! Tabs with sessions of tmux, without a server: the test answers for tmux.

mod accounts;
mod again;
mod agent_gone;
pub mod agent_host;
mod agent_live;
mod agent_setup;
mod agent_setup_choice;
mod agent_setup_ends;
mod agent_setup_files;
mod agent_setup_reading;
mod agent_setup_removal;
mod agent_setup_room;
mod agent_setup_rows;
mod agent_setup_scroll;
mod agent_setup_words;
mod agents;
mod agents_counted;
mod agents_seen;
mod alerts;
mod alerts_answered;
mod alerts_clicked;
mod alerts_ended;
mod alerts_lost;
mod alerts_messages;
mod alerts_seen;
mod alerts_system;
mod alerts_text;
mod checking;
pub mod choosing;
mod choosing_again;
mod choosing_ends;
mod choosing_late;
mod choosing_shell;
mod codes;
mod creating;
mod creating_again;
mod creation_fails;
mod creation_unknown;
mod current_row;
mod ending;
mod ending_again;
mod ending_all;
mod ends;
mod fake;
mod going;
mod going_late;
mod going_next;
mod going_shared;
mod hidden;
mod listed;
mod losing;
mod new_session;
mod opening;
mod own;
mod own_again;
mod passwords;
mod pictures;
mod pins;
mod polls;
mod pressing;
mod quiet;
mod refused;
mod rows;
mod same_names;
mod saved;
mod spoken;
mod starting;
mod state_line;
mod turns;
mod typed;
mod unanswered;
mod unasked;
mod unchanged;
mod waiting_rows;
mod who_waits;
mod windows;
pub mod wire;

use std::rc::Rc;

pub use fake::{Tmux, mark_in};
use mrx_core::{NodeId, SavedSession};
use mrx_ssh::{ExecError, ExecOutput};

use super::*;
use wire::{Answer, Wire};

/// The session with the number 3.
pub fn billing(port: u16) -> SavedSession {
    SavedSession {
        pid: 812,
        start: 1_798_300_000,
        id: 3,
        created: 1_798_300_100,
        name: "billing".into(),
        host: "127.0.0.1".into(),
        port,
        user: "admin".into(),
    }
}

impl Fixture {
    /// As a double click on the session in the tree.
    pub fn open_session(&self, server: NodeId, session: SavedSession, cx: &mut TestAppContext) {
        self.update(cx, |main, window, cx| {
            main.open_session(server, session, window, cx);
        });
        self.frame(cx);
    }

    /// The connection of the tab goes, and this one takes its place.
    pub fn wire(&self, index: usize, cx: &mut TestAppContext) -> Wire {
        let wire = Wire::default();
        self.update(cx, |main, _, cx| {
            let tab = main.tabs.iter_mut().nth(index).unwrap();
            // What the real connection still says does not count.
            tab.events = None;
            tab.new_client();
            tab.attach(Some(Rc::new(wire.clone())), cx);
        });
        wire
    }
}

/// A server and a tab that connects to its session.
async fn opened(cx: &mut TestAppContext) -> (Fixture, NodeId, TcpListener, Wire) {
    let fixture = Fixture::new(cx).await;
    let (server, port) = silent_server();
    let id = fixture.here(None, "web-01", port, cx);
    fixture.open_session(id, billing(port), cx);
    let wire = fixture.wire(0, cx);
    (fixture, id, server, wire)
}

/// The same, up to the running client.
async fn shown(cx: &mut TestAppContext) -> (Fixture, NodeId, TcpListener, Wire) {
    let (fixture, id, server, wire) = opened(cx).await;
    fixture.event(0, SessionEvent::LoggedIn, cx);
    wire.find(&Tmux::new(&[(3, "billing")]), cx);
    fixture.event(0, SessionEvent::Connected, cx);
    assert_eq!(fixture.state(0, cx), "connected");
    // The tree wants to know the sessions too.
    wire.find(&Tmux::new(&[(3, "billing")]), cx);
    (fixture, id, server, wire)
}
