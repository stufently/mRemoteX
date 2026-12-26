//! While a person thinks about a question of the login.

use std::time::{Duration, Instant};

use mrx_ssh::{SessionEvent, SshError};
use russh::Disconnect;
use tokio::time::{sleep, timeout};

use super::common::PATIENCE;
use super::common::login::answer;
use super::questions::{CODE, assert_failed, start, without_password};
use super::server::{Behavior, serve, serve_and_control};

#[tokio::test(flavor = "multi_thread")]
async fn time_of_the_human_does_not_count() {
    let limit = Duration::from_secs(1);
    for (behavior, asks_itself) in [
        (Behavior::Asks(&[("Code: ", false)]), true),
        (Behavior::Drops(""), false),
    ] {
        let (port, _) = serve(behavior).await;
        let mut request = without_password(port);
        request.timeouts.auth = limit;
        let (mut session, mut questions) = start(request);
        let sender = match asks_itself {
            true => questions.server().await.1,
            false => questions.password().await.1,
        };
        sleep(limit + Duration::from_secs(1)).await;
        session.assert_quiet();
        answer(sender, &[CODE]);
        session.connected().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_limit_of_the_login_counts_again_after_an_answer() {
    let (port, _) = serve(Behavior::StallsAfterCode).await;
    let mut request = without_password(port);
    request.timeouts.auth = Duration::from_secs(1);
    let (mut session, mut questions) = start(request);
    let (_, sender) = questions.server().await;
    answer(sender, &[CODE]);
    let start = Instant::now();
    let event = session.end().await;
    assert_failed(&event, |error| matches!(error, SshError::ConnectTimeout));
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[tokio::test(flavor = "multi_thread")]
async fn closing_the_tab_ends_the_question() {
    for behavior in [Behavior::Asks(&[("Code: ", false)]), Behavior::Drops("")] {
        let (port, _) = serve(behavior).await;
        let (mut session, mut questions) = start(without_password(port));
        let (_, mut sender) = questions.next().await;
        session.handle.close();
        let event = session.end().await;
        assert!(
            matches!(event, SessionEvent::Closed { exit_status: None }),
            "{event:?}"
        );
        timeout(PATIENCE, sender.closed())
            .await
            .expect("the question is withdrawn");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_leaves_ends_the_question() {
    // While russh waits for the answers to a question of the server, it reads nothing.
    for behavior in [Behavior::Asks(&[("Code: ", false)]), Behavior::Drops("")] {
        let (port, _, control) = serve_and_control(behavior).await;
        let (mut session, mut questions) = start(without_password(port));
        let (_, mut sender) = questions.next().await;
        sleep(Duration::from_millis(200)).await;
        session.assert_quiet();
        // A message and then the end of the connection.
        let control = control.await.unwrap();
        let reason = Disconnect::ByApplication;
        let sent = control.disconnect(reason, "too slow".into(), String::new());
        sent.await.unwrap();
        let event = session.end().await;
        assert_failed(&event, |error| matches!(error, SshError::ConnectionLost));
        timeout(PATIENCE, sender.closed())
            .await
            .expect("the question is withdrawn");
    }
}
