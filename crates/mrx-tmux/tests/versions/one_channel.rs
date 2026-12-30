//! A server with `MaxSessions 1`: a connection has room for the list or for the client.

use std::time::Instant;

use mrx_ssh::{ExecError, ExecLimits};
use mrx_tmux::poll::{self, Found};

use super::client::shown;
use super::common::{PATIENCE, TestSession};
use super::stand::{SERVERS, Stand, log_in, mark};

const ONE_CHANNEL: u16 = 2226;

async fn list(session: &TestSession) -> Result<Found, ExecError> {
    let mark = mark();
    let script = poll::script(&mark);
    let limits = ExecLimits {
        time: PATIENCE,
        bytes: 1024 * 1024,
    };
    let answer = session.handle.exec(script.command, script.stdin, limits);
    let output = answer.await.unwrap()?;
    Ok(poll::read(&mark, &output.stdout, &output.stderr).unwrap())
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn the_list_and_the_client_take_turns() {
    let mut tab = Stand::with(&SERVERS[2], ONE_CHANNEL, "mrx").await;
    let key = tab.created("billing", "").await;
    assert_eq!(tab.poll().await.sessions[0].key, key);
    let pid = tab.attach(&key).await;
    assert_eq!(list(&tab.session).await.unwrap_err(), ExecError::NoChannel);

    // The connection only for the list, while the client runs.
    let own = log_in("sshd", ONE_CHANNEL, "mrx").await;
    let start = Instant::now();
    while shown(&list(&own).await.unwrap()) != Some(vec![(pid, key.id)]) {
        assert!(start.elapsed() < PATIENCE, "no client");
    }

    // And the look after the client has gone.
    tab.detach().await;
    let found = tab.poll().await;
    assert_eq!((found.sessions[0].key, found.clients), (key, Some(vec![])));
    tab.stop_tmux().await;
}
