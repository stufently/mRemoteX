//! The polls of one server.

mod channels;

use mrx_tmux::poll::PollProblem;
use mrx_tmux::watch::{Begins, Next, PollFailure, Rows, Watch};

use super::{Clock, found, session};

const FAILED: PollFailure = PollFailure::Failed;

struct Server {
    clock: Clock,
    watch: Watch<char>,
}

impl Server {
    fn new(connections: &str) -> Self {
        let mut watch = Watch::default();
        connections
            .chars()
            .for_each(|c| watch.connected(c, Begins::ByPerson));
        let clock = Clock::new();
        Self { clock, watch }
    }

    fn next(&self, now: u64) -> Next<char> {
        self.watch.next(self.clock.at(now))
    }

    fn at(&self, moment: u64) -> Next<char> {
        Next::At(self.clock.at(moment))
    }

    /// A poll that is due over this connection.
    fn begin(&mut self, connection: char, now: u64) {
        assert_eq!(self.next(now), Next::Poll(connection), "{now}");
        self.watch.begun(connection, self.clock.at(now));
    }

    fn fail(&mut self, connection: char, failure: PollFailure, now: u64) {
        self.begin(connection, now);
        self.watch
            .answered(connection, Err(failure), self.clock.at(now));
    }

    fn find(&mut self, connection: char, ids: &[u32], now: u64) {
        self.begin(connection, now);
        self.watch
            .answered(connection, Ok(found(ids)), self.clock.at(now));
    }
}

#[test]
fn a_poll_waits_for_the_one_before() {
    let mut server = Server::new("");
    assert_eq!(server.next(0), Next::Idle);
    server.watch.connected('a', Begins::ByPerson);
    server.begin('a', 0);
    assert_eq!(server.next(1), Next::Idle);
    assert_eq!(server.next(9), Next::Idle);
    server
        .watch
        .answered('a', Ok(found(&[1])), server.clock.at(9));
    assert_eq!(server.watch.state(), Rows::Live(vec![session(1)]));
    server.find('a', &[1, 2], 9);
    // From the beginning of the poll.
    assert_eq!(server.next(10), server.at(12));
    assert_eq!(server.next(12), Next::Poll('a'));
}

#[test]
fn another_connection_takes_over_at_once() {
    let mut server = Server::new("ab");
    server.begin('a', 0);
    server.watch.gone('a');
    server.begin('b', 0);
    // The answer comes too late.
    server
        .watch
        .answered('a', Ok(found(&[9])), server.clock.at(1));
    assert_eq!(server.watch.state(), Rows::None);
    assert_eq!(server.next(1), Next::Idle);
    server
        .watch
        .answered('b', Ok(found(&[1])), server.clock.at(1));
    assert_eq!(server.watch.state(), Rows::Live(vec![session(1)]));
}

#[test]
fn a_connection_that_hangs_does_not_hide_a_good_one() {
    let mut server = Server::new("ab");
    server.fail('a', FAILED, 0);
    server.find('b', &[1], 3);
    server.find('b', &[1], 6);
    server.watch.gone('b');
    assert_eq!(server.next(9), Next::Poll('a'));
}

#[test]
fn the_third_failure_means_no_data() {
    let mut server = Server::new("a");
    server.find('a', &[1], 0);
    let garbled = PollFailure::Problem(PollProblem::Garbled);
    let not_allowed = PollFailure::Problem(PollProblem::NotAllowed);
    server.fail('a', FAILED, 3);
    server.fail('a', garbled, 6);
    assert_eq!(server.watch.state(), Rows::Live(vec![session(1)]));
    server.fail('a', not_allowed, 9);
    assert_eq!(server.watch.state(), Rows::NoData(vec![session(1)]));
    assert_eq!(server.next(9), server.at(39));
    server.fail('a', FAILED, 39);
    assert_eq!(server.next(39), server.at(69));

    server.find('a', &[2], 69);
    assert_eq!(server.watch.state(), Rows::Live(vec![session(2)]));
    // All begins anew.
    server.fail('a', FAILED, 72);
    server.fail('a', FAILED, 75);
    assert_eq!(server.next(75), server.at(78));
    assert_eq!(server.watch.state(), Rows::Live(vec![session(2)]));
}

/// The pause is long because of the connections before.
#[test]
fn a_new_connection_is_asked_at_once_after_failures() {
    let mut server = Server::new("a");
    for now in [0, 3, 6] {
        server.fail('a', FAILED, now);
    }
    server.watch.connected('b', Begins::ByPerson);
    server.find('b', &[1], 7);
    // But not while all is well.
    server.watch.connected('c', Begins::ByPerson);
    assert_eq!(server.next(8), server.at(10));
}

#[test]
fn a_server_without_tmux_is_asked_seldom() {
    for problem in [PollProblem::NoTmux, PollProblem::TooOld] {
        let mut server = Server::new("a");
        server.find('a', &[1], 0);
        server.fail('a', PollFailure::Problem(problem), 3);
        assert_eq!(server.watch.state(), Rows::None);
        assert_eq!(server.next(3), server.at(33));
        // Somebody has installed it.
        server.find('a', &[1], 33);
        assert_eq!(server.next(33), server.at(36));
    }
}

#[test]
fn without_a_connection_the_rows_stay() {
    let mut server = Server::new("ab");
    server.find('a', &[1], 0);
    server.watch.gone('a');
    assert_eq!(server.watch.state(), Rows::Live(vec![session(1)]));
    server.watch.gone('b');
    assert_eq!(server.watch.state(), Rows::Disconnected(vec![session(1)]));
    assert_eq!(server.next(1), Next::Idle);

    server.watch.connected('c', Begins::ByPerson);
    // Nothing is known yet.
    assert_eq!(server.watch.state(), Rows::Disconnected(vec![session(1)]));
    server.find('c', &[], 1);
    assert_eq!(server.watch.state(), Rows::Live(vec![]));
    server.watch.gone('c');
    assert_eq!(server.watch.state(), Rows::None);

    // Failures of the connections before do not count.
    server.watch.connected('d', Begins::ByPerson);
    server.find('d', &[1], 10);
    server.fail('d', FAILED, 13);
    server.fail('d', FAILED, 16);
    server.watch.gone('d');
    server.watch.connected('e', Begins::ByPerson);
    server.fail('e', FAILED, 17);
    assert_eq!(server.watch.state(), Rows::Disconnected(vec![session(1)]));
    assert_eq!(server.next(17), server.at(20));
}

#[test]
fn debug_shows_no_name() {
    let mut server = Server::new("a");
    server.find('a', &[1], 0);
    let text = format!("{:?}", server.watch.state());
    assert!(text.contains("Live") && !text.contains("hunter2"), "{text}");
}
