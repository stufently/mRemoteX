use std::sync::Arc;

use mrx_ssh::{SessionEvent, SshError};
use mrx_term::{GridSize, Offers, TerminalModel};
use mrx_tmux::Mark;
use tokio::sync::mpsc::UnboundedReceiver;

use super::*;
use crate::terminal_view::{SharedTerminal, ViewSink};

const LINE: &str = "MRX000000000000002a4711\r\n";

fn mark() -> Mark {
    Mark::new(42_u64.to_be_bytes())
}

struct Fixture {
    shared: Arc<SharedTerminal>,
    client: Arc<Client>,
    sink: ClientSink,
    events: UnboundedReceiver<SessionEvent>,
}

impl Fixture {
    fn new() -> Self {
        let shared = SharedTerminal::new(TerminalModel::new(
            GridSize::new(80, 24),
            100,
            Offers::default(),
        ));
        let (view, events) = ViewSink::new(shared.clone());
        let client = Arc::new(Client::default());
        let sink = ClientSink {
            inner: CountingSink {
                view,
                traffic: Arc::default(),
            },
            client: client.clone(),
        };
        Self {
            shared,
            client,
            sink,
            events,
        }
    }

    fn line(&self) -> String {
        self.shared
            .model
            .lock()
            .screen()
            .line_text(0)
            .trim_end()
            .to_owned()
    }
}

const EXITED: SessionEvent = SessionEvent::Exited {
    exit_status: Some(1),
};

#[test]
fn the_first_line_is_for_the_program() {
    let mut fixture = Fixture::new();
    fixture.client.expect(&mark());
    fixture.sink.on_event(SessionEvent::Connected);
    fixture.sink.on_output(b"Last login: today\r\n");
    let (start, rest) = LINE.split_at(8);
    fixture.sink.on_output(start.as_bytes());
    assert_eq!(
        (fixture.client.pid(), fixture.line()),
        (None, String::new())
    );
    // The answer to a question of tmux goes back.
    let reply = fixture
        .sink
        .on_output(format!("{rest}tmux\x1b[6n").as_bytes());
    assert_eq!(reply, b"\x1b[1;5R");
    assert_eq!(
        (fixture.client.pid(), fixture.line()),
        (Some(4711), "tmux".into())
    );
    fixture.sink.on_output(LINE.as_bytes());
    assert!(fixture.line().starts_with("tmuxMRX"), "only the first one");

    fixture.sink.on_event(EXITED);
    assert_eq!(fixture.client.pid(), None);
    // The next client on the same connection.
    fixture.client.expect(&mark());
    fixture
        .sink
        .on_output(LINE.replace("4711", "4712").as_bytes());
    assert_eq!(fixture.client.pid(), Some(4712));
    fixture.client.expect(&mark());
    assert_eq!(fixture.client.pid(), None);
}

/// It says why, and it must be there before the window hears of the end.
#[test]
fn what_a_failed_command_writes_is_shown() {
    for end in [EXITED, SessionEvent::Failed(SshError::ConnectionLost)] {
        let mut fixture = Fixture::new();
        fixture.client.expect(&mark());
        fixture.sink.on_output(b"exec: /bin/sh: not found");
        assert_eq!(fixture.line(), "");
        fixture.sink.on_event(end);
        assert!(fixture.events.try_recv().is_ok());
        assert_eq!(fixture.line(), "exec: /bin/sh: not found");
        assert_eq!(fixture.client.pid(), None);
    }
}

#[test]
fn a_connection_that_was_left_draws_nothing() {
    let mut fixture = Fixture::new();
    fixture.client.expect(&mark());
    fixture.sink.on_output(format!("{LINE}tmux").as_bytes());
    fixture.client.leave();
    assert_eq!(fixture.client.pid(), None);
    assert_eq!(fixture.sink.on_output(b"\x1b[6n and more"), b"");
    assert_eq!(fixture.line(), "tmux");
}
