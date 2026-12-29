//! Connections that have no room for a poll.

use mrx_tmux::watch::{Begins, Next, PollFailure, Rows};

use super::super::session;
use super::{FAILED, Server};

#[test]
fn a_busy_connection_gets_one_more_of_our_own() {
    let mut server = Server::new("a");
    server.fail('a', PollFailure::NoChannel, 0);
    assert_eq!(server.next(0), Next::OpenOwn);
    assert_eq!(server.next(1), Next::Idle);
    assert_eq!(server.watch.state(), Rows::None);
    server.watch.own_connected('o');
    server.find('o', &[1], 5);
    server.find('o', &[1], 8);
    // It is refused, too. Another one would not be better.
    server.fail('o', PollFailure::NoChannel, 11);
    assert_eq!(server.next(11), server.at(41));
    assert_eq!(server.watch.state(), Rows::NoData(vec![session(1)]));
}

/// A program in a tab may have ended and given its place back.
#[test]
fn busy_connections_are_tried_again_in_turn() {
    let mut server = Server::new("ab");
    server.fail('a', PollFailure::NoChannel, 0);
    server.fail('b', PollFailure::NoChannel, 1);
    assert_eq!(server.next(1), Next::OpenOwn);
    server.watch.own_failed();
    for (connection, now) in [('a', 31), ('b', 61), ('a', 91)] {
        assert_eq!(server.next(now - 1), server.at(now));
        server.fail(connection, PollFailure::NoChannel, now);
        assert_eq!(server.watch.state(), Rows::NoData(vec![]));
    }
    server.find('b', &[1], 121);
    assert_eq!(server.watch.state(), Rows::Live(vec![session(1)]));
    assert_eq!(server.next(121), server.at(124));
    // Again no channel, and still no other login.
    server.fail('b', PollFailure::NoChannel, 124);
    assert_eq!(server.next(124), server.at(154));
    assert_eq!(server.watch.state(), Rows::NoData(vec![session(1)]));
}

/// What happens to the first one of our own, who connects the tab after that, and whether there
/// is another one then.
#[test]
fn another_connection_of_our_own_needs_a_new_tab() {
    type Happens = fn(&mut Server);
    let failed: Happens = |server| server.watch.own_failed();
    let dropped: Happens = |server| server.watch.own_dropped();
    let lost: Happens = |server| {
        server.watch.own_connected('o');
        server.watch.gone('o');
    };
    for (what, happens, begins, opens) in [
        ("failed", failed, Begins::Alone, false),
        ("failed", failed, Begins::ByPerson, true),
        ("dropped", dropped, Begins::Alone, true),
        ("lost", lost, Begins::Alone, true),
    ] {
        let mut server = Server::new("a");
        server.fail('a', PollFailure::NoChannel, 0);
        assert_eq!(server.next(0), Next::OpenOwn);
        happens(&mut server);
        assert_eq!(server.watch.state(), Rows::NoData(vec![]));
        assert_eq!(server.next(1000), Next::Poll('a'), "{what}: the same tab");
        server.watch.gone('a');
        server.watch.connected('b', begins);
        server.fail('b', PollFailure::NoChannel, 1000);
        let next = server.next(1000);
        assert_eq!(next == Next::OpenOwn, opens, "{what} {begins:?}");
    }
}

#[test]
fn without_the_last_free_connection_there_is_no_data() {
    let mut server = Server::new("a");
    server.fail('a', PollFailure::NoChannel, 0);
    assert_eq!(server.next(0), Next::OpenOwn);
    server.watch.connected('b', Begins::Alone);
    server.watch.own_connected('o');
    server.find('b', &[1], 0);
    server.watch.gone('b');
    assert_eq!(server.watch.state(), Rows::Live(vec![session(1)]));
    server.watch.gone('o');
    assert_eq!(server.watch.state(), Rows::NoData(vec![session(1)]));
    assert_eq!(server.next(0), server.at(30));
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
    let (mut now, mut polls, mut own, mut busy) = (0, 0, 0, 0);
    let mut hung = [('a', 0), ('o', 0)];
    while polls < 28 {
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
                if polls == 18 {
                    busy = now;
                }
            }
            Next::At(moment) => now = (moment - server.clock.at(0)).as_secs(),
            Next::OpenOwn => {
                own += 1;
                server.watch.own_connected('o');
            }
            Next::Idle => panic!("{polls} polls"),
        }
    }
    // Then only one try in half a minute.
    assert_eq!((now - busy, own), (300, 1));
    assert_eq!(server.watch.state(), Rows::NoData(vec![]));
}
