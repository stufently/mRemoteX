//! An SSH server that does what the test wants.

mod shell;

use std::borrow::Cow;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use russh::keys::key::safe_rng;
use russh::keys::{Algorithm, PrivateKey};
use russh::server::{Auth, ChannelOpenHandle, Config, Handler, Msg, Response, Session};
use russh::{Channel, ChannelId, MethodKind, MethodSet};
use tokio::net::TcpListener;

/// How long a session waits for more output after the exit of the shell.
pub const EXIT_SILENCE: Duration = Duration::from_secs(3);
pub const SLOW_OUTPUT: Duration = Duration::from_millis(1200);

#[derive(Clone, Copy)]
pub enum Behavior {
    /// Keyboard-interactive only, with these prompts (text, echo) in turn.
    Asks(&'static [(&'static str, bool)]),
    /// The password is right, but the server wants more.
    PasswordIsHalf,
    /// The connection breaks when the password comes.
    HangsUp,
    /// Login works. The shell writes this and the connection breaks.
    Drops(&'static str),
    /// Login works. The shell reports status 7, writes this and ends.
    StatusFirst(&'static str),
    /// Login works. The shell reports status 7 and writes these one by one, with
    /// SLOW_OUTPUT before each. The channel stays open.
    StatusWithoutClose(&'static [&'static str]),
    /// Login works. A signal ends the shell. The channel stays open.
    SignalWithoutClose,
    /// Login works. The shell writes this and ends with status 7, or by a signal,
    /// before it is confirmed. The channel stays open.
    EndsEarly(&'static str, Option<u32>),
    /// Login works. The shell reports status 7. The channel stays open, and
    /// messages without output keep coming.
    StatusThenNoise,
    /// Login works. The shell writes this many bytes before it is confirmed.
    WritesEarly(usize),
    /// Never answers a login request.
    Stalls,
}

#[derive(Clone)]
struct Server {
    behavior: Behavior,
    prompts_sent: usize,
    received: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn next_prompt(&mut self) -> Auth {
        let Behavior::Asks(prompts) = self.behavior else {
            return Auth::reject();
        };
        let Some(prompt) = prompts.get(self.prompts_sent) else {
            return Auth::Accept;
        };
        self.prompts_sent += 1;
        let prompts = if prompt.0.is_empty() {
            Vec::new()
        } else {
            vec![(Cow::Borrowed(prompt.0), prompt.1)]
        };
        Auth::Partial {
            name: "".into(),
            instructions: "".into(),
            prompts: prompts.into(),
        }
    }
}

impl Handler for Server {
    type Error = russh::Error;

    async fn auth_none(&mut self, _: &str) -> Result<Auth, Self::Error> {
        let method = match self.behavior {
            Behavior::Stalls => std::future::pending().await,
            Behavior::Asks(_) => MethodKind::KeyboardInteractive,
            _ => MethodKind::Password,
        };
        Ok(Auth::Reject {
            proceed_with_methods: Some(MethodSet::from(&[method][..])),
            partial_success: false,
        })
    }

    async fn auth_password(&mut self, _: &str, password: &str) -> Result<Auth, Self::Error> {
        self.received.lock().unwrap().push(password.to_owned());
        match self.behavior {
            Behavior::HangsUp => Err(russh::Error::Disconnect),
            Behavior::PasswordIsHalf => Ok(Auth::Reject {
                proceed_with_methods: Some(MethodSet::from(&[MethodKind::KeyboardInteractive][..])),
                partial_success: true,
            }),
            Behavior::Drops(_)
            | Behavior::StatusFirst(_)
            | Behavior::StatusWithoutClose(_)
            | Behavior::SignalWithoutClose
            | Behavior::EndsEarly(..)
            | Behavior::StatusThenNoise
            | Behavior::WritesEarly(_) => Ok(Auth::Accept),
            Behavior::Asks(_) | Behavior::Stalls => Ok(Auth::reject()),
        }
    }

    async fn auth_keyboard_interactive<'a>(
        &'a mut self,
        _: &str,
        _: &str,
        response: Option<Response<'a>>,
    ) -> Result<Auth, Self::Error> {
        for answer in response.into_iter().flatten() {
            let answer = String::from_utf8_lossy(&answer).into_owned();
            self.received.lock().unwrap().push(answer);
        }
        Ok(self.next_prompt())
    }

    async fn channel_open_session(
        &mut self,
        _: Channel<Msg>,
        reply: ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        reply.accept().await;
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
        shell::start(self.behavior, channel, session)
    }
}

/// Starts a server for one connection. Gives its port and what it gets.
pub async fn serve(behavior: Behavior) -> (u16, Arc<Mutex<Vec<String>>>) {
    let received = Arc::new(Mutex::new(Vec::new()));
    let server = Server {
        behavior,
        prompts_sent: 0,
        received: received.clone(),
    };
    let mut config = Config::default();
    config.keys = vec![PrivateKey::random(&mut safe_rng(), Algorithm::Ed25519).unwrap()];
    config.auth_rejection_time = Duration::ZERO;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        // A client that leaves early is no concern of the server.
        if let Ok(session) = russh::server::run_stream(Arc::new(config), stream, server).await {
            let _ = session.await;
        }
    });
    (port, received)
}
