//! A server that does what sshd does not. It has a thread of its own and tells what it sees.

use std::sync::Arc;
use std::time::Duration;

use mrx_ssh::AuthMethod;
use mrx_ssh::{Begin, SessionEvent};
use russh::keys::key::safe_rng;
use russh::keys::{Algorithm, PrivateKey};
use russh::server::{Auth, ChannelOpenHandle, Config, Handler, Msg, Session, run_stream};
use russh::{Channel, ChannelId, ChannelOpenFailure};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::time::{sleep, timeout};

use super::common::{PATIENCE, TestSession, request};
use super::start;

#[derive(Clone, Copy, Default)]
pub struct Behavior {
    /// How long it takes to answer a request for a channel.
    pub opens_after: Duration,
    /// How many channels are refused first.
    pub refusals: usize,
    pub program: Program,
}

/// What a command or a shell does.
#[derive(Clone, Copy, Default)]
pub enum Program {
    /// Does not even start.
    #[default]
    Silent,
    /// The channel is closed instead of an answer.
    Closed,
    /// The server does not want to run it.
    Refused,
    /// Writes something and ends with 7. Then the connection goes, and the channel with it.
    Cut,
}

#[derive(PartialEq, Eq, Debug)]
pub enum Seen {
    Opening,
    Program,
    Closed,
}

struct Server {
    behavior: Behavior,
    seen: mpsc::UnboundedSender<Seen>,
}

impl Server {
    fn run(&self, channel: ChannelId, session: &mut Session) -> Result<(), russh::Error> {
        let _ = self.seen.send(Seen::Program);
        match self.behavior.program {
            Program::Silent => Ok(()),
            Program::Closed => session.close(channel),
            Program::Refused => session.channel_failure(channel),
            Program::Cut => {
                session.channel_success(channel)?;
                session.data(channel, &b"half"[..])?;
                session.exit_status_request(channel, 7)?;
                session.disconnect(russh::Disconnect::ByApplication, "", "")
            }
        }
    }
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
        let _ = self.seen.send(Seen::Opening);
        let refused = self.behavior.refusals > 0;
        self.behavior.refusals = self.behavior.refusals.saturating_sub(1);
        let delay = self.behavior.opens_after;
        tokio::spawn(async move {
            sleep(delay).await;
            match refused {
                true => reply.reject(ChannelOpenFailure::ConnectFailed).await,
                false => reply.accept().await,
            }
        });
        Ok(())
    }

    async fn pty_request(
        &mut self,
        channel: ChannelId,
        _: &str,
        _: u32,
        _: u32,
        _: u32,
        _: u32,
        _: &[(russh::Pty, u32)],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.channel_success(channel)
    }

    async fn shell_request(
        &mut self,
        channel: ChannelId,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        self.run(channel, session)
    }

    async fn exec_request(
        &mut self,
        channel: ChannelId,
        _: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        self.run(channel, session)
    }

    async fn channel_close(&mut self, _: ChannelId, _: &mut Session) -> Result<(), Self::Error> {
        let _ = self.seen.send(Seen::Closed);
        Ok(())
    }
}

pub type Sight = mpsc::UnboundedReceiver<Seen>;

/// Connects to a new server.
pub fn connect(behavior: Behavior, begin: Begin) -> (TestSession, Sight) {
    let (sender, seen) = mpsc::unbounded_channel();
    let server = Server {
        behavior,
        seen: sender,
    };
    let mut config = Config::default();
    config.keys = vec![PrivateKey::random(&mut safe_rng(), Algorithm::Ed25519).unwrap()];
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    std::thread::spawn(move || {
        runtime.block_on(async move {
            let listener = TcpListener::from_std(listener).unwrap();
            let (stream, _) = listener.accept().await.unwrap();
            if let Ok(session) = run_stream(Arc::new(config), stream, server).await {
                let _ = session.await;
            }
        });
    });
    let mut request = request("127.0.0.1", port, AuthMethod::Password(None));
    request.begin = begin;
    (start(request), seen)
}

/// Connects and waits after the login.
pub async fn log_in(behavior: Behavior) -> (TestSession, Sight) {
    let (mut session, seen) = connect(behavior, Begin::Wait);
    assert!(matches!(session.event().await, SessionEvent::LoggedIn));
    (session, seen)
}

pub async fn next(seen: &mut Sight) -> Seen {
    let next = timeout(PATIENCE, seen.recv()).await;
    next.expect("the server sees nothing").expect("a server")
}
