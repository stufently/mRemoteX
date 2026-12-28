//! Connections that have no room for a poll.

use mrx_tmux::watch::{Next, PollFailure, Rows};

use super::super::session;
use super::{FAILED, Server};

#[test]
fn a_busy_connection_gets_one_more_of_our_own() {
    let mut server = Server::new("a");
    server.fail('a', PollFailure::NoChannel, 0);
    assert_eq!(server.next(0), Next::OpenOwn);
    assert_eq!(server.next(1), Next::Idle);
    assert_eq!(server.watch.state(), Rows::None);
    server.watch.connected('o');
    server.find('o', &[1], 5);
    server.find('o', &[1], 8);
    // It is refused, too. Another one would not be better.
    server.fail('o', PollFailure::NoChannel, 11);
    assert_eq!(server.next(11), Next::Idle);
    assert_eq!(server.watch.state(), Rows::NoData(vec![session(1)]));
}

#[test]
fn without_our_own_connection_only_a_new_tab_helps() {
    let mut server = Server::new("a");
    server.fail('a', PollFailure::NoChannel, 0);
    assert_eq!(server.next(0), Next::OpenOwn);
    server.watch.own_failed();
    assert_eq!(server.watch.state(), Rows::NoData(vec![]));
    assert_eq!(server.next(1000), Next::Idle);
    server.watch.connected('b');
    server.fail('b', PollFailure::NoChannel, 1000);
    assert_eq!(server.next(1000), Next::OpenOwn);
}

#[test]
fn without_the_last_free_connection_there_is_no_data() {
    let mut server = Server::new("a");
    server.fail('a', PollFailure::NoChannel, 0);
    assert_eq!(server.next(0), Next::OpenOwn);
    server.watch.connected('o');
    server.find('o', &[1], 0);
    server.watch.gone('o');
    assert_eq!(server.watch.state(), Rows::NoData(vec![session(1)]));
    assert_eq!(server.next(100), Next::Idle);
}

#[test]
fn a_free_connection_comes_before_one_of_our_own() {
    let mut server = Server::new("ab");
    server.fail('a', PollFailure::NoChannel, 0);
    server.find('b', &[1], 0);
    server.watch.gone('b');
    assert_eq!(server.next(3), Next::OpenOwn);
}

/// Eight commands that hang take all places of a connection until it ends.
#[test]
fn a_server_that_hangs_is_not_asked_without_end() {
    let mut server = Server::new("a");
    let (mut now, mut polls, mut own) = (0, 0, 0);
    let mut hung = [('a', 0), ('o', 0)];
    loop {
        match server.next(now) {
            Next::Poll(connection) => {
                server.watch.begun(connection, server.clock.at(now));
                let (_, hung) = hung.iter_mut().find(|(c, _)| *c == connection).unwrap();
                let failure = if *hung == 8 {
                    PollFailure::NoChannel
                } else {
                    *hung += 1;
                    now += 12;
                    FAILED
                };
                server
                    .watch
                    .answered(connection, Err(failure), server.clock.at(now));
                polls += 1;
            }
            Next::At(moment) => now = (moment - server.clock.at(0)).as_secs(),
            Next::OpenOwn => {
                own += 1;
                server.watch.connected('o');
            }
            Next::Idle => break,
        }
        assert!(polls < 100);
    }
    assert_eq!((polls, own), (18, 1));
    assert_eq!(server.watch.state(), Rows::NoData(vec![]));
}
