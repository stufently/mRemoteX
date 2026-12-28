//! A server that has room for one channel.

use std::time::Duration;

use mrx_ssh::{Begin, ExecError, Program, SessionEvent};

use super::common::{password, to_fixture};
use super::{PLENTY, assert_exec_works, exec, no_longer_than, start};

const ONE_SESSION: u16 = 2226;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn one_channel_is_enough_for_one_thing_at_a_time() {
    let mut request = to_fixture(ONE_SESSION, password());
    request.begin = Begin::Wait;
    let mut session = start(request);
    assert!(matches!(session.event().await, SessionEvent::LoggedIn));
    for _ in 0..50 {
        assert_exec_works(&session.handle).await;
    }
    // A command that was ended gives its place back, too.
    let limits = no_longer_than(Duration::from_millis(500));
    let result = exec(&session.handle, "exec sleep 60", limits).await;
    assert_eq!(result.unwrap_err(), ExecError::Timeout);

    for _ in 0..10 {
        session.handle.start(Program::Shell);
        session.connected().await;
        let refused = exec(&session.handle, "true", PLENTY).await;
        assert_eq!(refused.unwrap_err(), ExecError::NoChannel);

        session.handle.send(b"exit\n".to_vec());
        let event = session.event().await;
        assert!(matches!(event, SessionEvent::Exited { .. }), "{event:?}");
        assert_exec_works(&session.handle).await;
    }
}
