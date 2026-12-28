//! A server that opens channels late or not at once, and never answers a command.

use std::time::Duration;

use mrx_ssh::ExecError;
use tokio::time::{Instant, sleep};

use super::common::PATIENCE;
use super::server::{Behavior, Seen, log_in, next};
use super::{PLENTY, exec, no_longer_than};

const LIMIT: Duration = Duration::from_millis(300);
/// How many commands one connection runs at a time.
const PLACES: usize = 8;

/// Neither a command that ignores the end of its time nor a channel that opens after it may
/// stay behind.
#[tokio::test(flavor = "multi_thread")]
async fn a_channel_is_closed_after_the_time_is_over() {
    for opens_after in [Duration::ZERO, LIMIT * 3] {
        let (mut session, mut seen) = log_in(Behavior {
            opens_after,
            ..Behavior::default()
        })
        .await;
        let result = exec(&session.handle, "true", no_longer_than(LIMIT)).await;
        assert_eq!(result.unwrap_err(), ExecError::Timeout);
        while next(&mut seen).await != Seen::Closed {}
        session.assert_quiet();
    }
}

/// sshd with one place refuses a channel that comes right behind the end of another one.
#[tokio::test(flavor = "multi_thread")]
async fn only_the_second_refusal_counts() {
    for (refusals, limits, error) in [
        (1, no_longer_than(LIMIT), ExecError::Timeout),
        (2, PLENTY, ExecError::NoChannel),
    ] {
        let (session, _seen) = log_in(Behavior {
            refusals,
            ..Behavior::default()
        })
        .await;
        let result = exec(&session.handle, "true", limits).await;
        assert_eq!(result.unwrap_err(), error, "{refusals} refusals");
    }
}

/// On one thread: while the test holds it, the open channel and the end of the time both come,
/// and the command sees them together.
#[tokio::test]
async fn a_command_is_not_sent_after_its_time() {
    let (session, mut seen) = log_in(Behavior::default()).await;
    let limits = no_longer_than(LIMIT);
    let answer = session.handle.exec("true", Vec::new(), limits);
    assert_eq!(next(&mut seen).await, Seen::Opening);
    std::thread::sleep(LIMIT * 2);
    assert_eq!(answer.await.unwrap().unwrap_err(), ExecError::Timeout);
    assert_eq!(next(&mut seen).await, Seen::Closed);
}

/// Whether the server never opens the channels or never closes them: they do not pile up.
#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_never_answers_gets_few_channels() {
    for opens_after in [Duration::ZERO, PATIENCE * 100] {
        let (session, mut seen) = log_in(Behavior {
            opens_after,
            ..Behavior::default()
        })
        .await;
        let run = |_| {
            let limits = no_longer_than(LIMIT);
            session.handle.exec("true", Vec::new(), limits)
        };
        for answer in (0..PLACES).map(run).collect::<Vec<_>>() {
            assert_eq!(answer.await.unwrap().unwrap_err(), ExecError::Timeout);
        }
        let result = exec(&session.handle, "true", no_longer_than(LIMIT)).await;
        assert_eq!(result.unwrap_err(), ExecError::NoChannel, "{opens_after:?}");

        let mut openings = 0;
        while let Ok(what) = seen.try_recv() {
            openings += usize::from(what == Seen::Opening);
        }
        assert_eq!(openings, PLACES);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_late_refusal_gives_the_place_back() {
    let (session, _seen) = log_in(Behavior {
        opens_after: LIMIT * 2,
        // Each command asks twice.
        refusals: PLACES * 2,
        ..Behavior::default()
    })
    .await;
    let run = |_| {
        let limits = no_longer_than(LIMIT);
        session.handle.exec("true", Vec::new(), limits)
    };
    for answer in (0..PLACES).map(run).collect::<Vec<_>>() {
        assert_eq!(answer.await.unwrap().unwrap_err(), ExecError::Timeout);
    }
    let start = Instant::now();
    loop {
        // Without a place the answer comes at once and the server is not asked.
        match exec(&session.handle, "true", no_longer_than(LIMIT)).await {
            Err(ExecError::Timeout) => return,
            Err(ExecError::NoChannel) => sleep(LIMIT / 10).await,
            other => panic!("{other:?}"),
        }
        assert!(start.elapsed() < PATIENCE, "no place comes back");
    }
}
