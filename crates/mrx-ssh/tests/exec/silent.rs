//! A server that opens channels late or not at once, and never answers a command. It runs in
//! the test, which sees every close.

use std::sync::Arc;
use std::time::Duration;

use mrx_ssh::{AuthMethod, Begin, ExecError, SessionEvent};
use russh::keys::key::safe_rng;
use russh::keys::{Algorithm, PrivateKey};
use russh::server::{Auth, ChannelOpenHandle, Config, Handler, Msg, Session, run_stream};
use russh::{Channel, ChannelId, ChannelOpenFailure};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::time::{sleep, timeout};

use super::common::{PATIENCE, TestSession, request};
use super::{PLENTY, exec, no_longer_than, start};

const LIMIT: Duration = Duration::from_millis(300);

struct Server {
    opens_after: Duration,
    /// How many channels are refused first.
    refusals: usize,
    closed: mpsc::UnboundedSender<ChannelId>,
}

impl Handler for Server {
    type Error = russh::Error;

    async fn auth_none(&mut self, _: &str) -> Result<Auth, Self::Error> {
        Ok(Auth::Accept)
    }

    async fn channel_open_session(
        &mut self,
        _: Channel<Msg>,
        reply: ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        if self.refusals > 0 {
            self.refusals -= 1;
            reply.reject(ChannelOpenFailure::ConnectFailed).await;
            return Ok(());
        }
        let delay = self.opens_after;
        tokio::spawn(async move {
            sleep(delay).await;
            reply.accept().await;
        });
        Ok(())
    }

    async fn channel_close(
        &mut self,
        channel: ChannelId,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        let _ = self.closed.send(channel);
        Ok(())
    }
}

/// Logs in and waits. The second part gets every channel that the client closes.
async fn log_in(
    opens_after: Duration,
    refusals: usize,
) -> (TestSession, mpsc::UnboundedReceiver<ChannelId>) {
    let (closed, closes) = mpsc::unbounded_channel();
    let server = Server {
        opens_after,
        refusals,
        closed,
    };
    let mut config = Config::default();
    config.keys = vec![PrivateKey::random(&mut safe_rng(), Algorithm::Ed25519).unwrap()];
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        if let Ok(session) = run_stream(Arc::new(config), stream, server).await {
            let _ = session.await;
        }
    });
    let mut request = request("127.0.0.1", port, AuthMethod::Password(None));
    request.begin = Begin::Wait;
    let mut session = start(request);
    assert!(matches!(session.event().await, SessionEvent::LoggedIn));
    (session, closes)
}

/// Neither a command that ignores the end of its time nor a channel that opens after it may
/// stay behind.
#[tokio::test(flavor = "multi_thread")]
async fn a_channel_is_closed_after_the_time_is_over() {
    for opens_after in [Duration::ZERO, LIMIT * 3] {
        let (mut session, mut closes) = log_in(opens_after, 0).await;
        let result = exec(&session.handle, "true", no_longer_than(LIMIT)).await;
        assert_eq!(result.unwrap_err(), ExecError::Timeout);
        let close = timeout(PATIENCE, closes.recv()).await;
        close.expect("the channel stays open").unwrap();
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
        let (session, _closes) = log_in(Duration::ZERO, refusals).await;
        let result = exec(&session.handle, "true", limits).await;
        assert_eq!(result.unwrap_err(), error, "{refusals} refusals");
    }
}
