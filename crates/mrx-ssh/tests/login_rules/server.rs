//! An SSH server that does what the test wants.

mod behavior;
mod prompts;
mod shell;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use russh::keys::key::safe_rng;
use russh::keys::{Algorithm, PrivateKey};
use russh::server::{
    Auth, ChannelOpenHandle, Config, Handle, Handler, Msg, Response, Session, VerifiedPublicKey,
};
use russh::{Channel, ChannelId, MethodKind, MethodSet};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

pub use behavior::{Behavior, Round};
pub use prompts::HOSTILE;

/// How long a session waits for more output after the exit of the shell.
pub const EXIT_SILENCE: Duration = Duration::from_secs(3);
pub const SLOW_OUTPUT: Duration = Duration::from_millis(1200);

#[derive(Clone)]
struct Server {
    behavior: Behavior,
    prompts_sent: usize,
    received: Arc<Mutex<Vec<String>>>,
}

impl Handler for Server {
    type Error = russh::Error;

    async fn auth_none(&mut self, _: &str) -> Result<Auth, Self::Error> {
        let method = match self.behavior {
            Behavior::Stalls => std::future::pending().await,
            Behavior::Asks(_)
            | Behavior::AsksAtOnce(_)
            | Behavior::AsksInGroups(_)
            | Behavior::StallsAfterCode => MethodKind::KeyboardInteractive,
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
            Behavior::PasswordIsHalf(_) => Ok(go_on(true, &[MethodKind::KeyboardInteractive])),
            Behavior::PasswordNeverAlone(_) => Ok(go_on(
                false,
                &[MethodKind::Password, MethodKind::KeyboardInteractive],
            )),
            Behavior::Drops(_)
            | Behavior::StatusFirst(_)
            | Behavior::StatusWithoutClose(_)
            | Behavior::SignalWithoutClose
            | Behavior::EndsEarly(..)
            | Behavior::StatusThenNoise
            | Behavior::KeyIsHalf
            | Behavior::WritesEarly(_) => Ok(Auth::Accept),
            _ => Ok(Auth::reject()),
        }
    }

    async fn auth_publickey(
        &mut self,
        _: &str,
        _: VerifiedPublicKey<'_>,
    ) -> Result<Auth, Self::Error> {
        Ok(match self.behavior {
            Behavior::KeyIsHalf => go_on(true, &[MethodKind::Password]),
            Behavior::KeyIsNotEnough => go_on(true, &[MethodKind::HostBased]),
            _ => Auth::reject(),
        })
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
            if let Behavior::StallsAfterCode = self.behavior {
                std::future::pending::<()>().await;
            }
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

fn go_on(partial_success: bool, methods: &[MethodKind]) -> Auth {
    Auth::Reject {
        proceed_with_methods: Some(MethodSet::from(methods)),
        partial_success,
    }
}

/// Starts a server for one connection. Gives its port and what it gets.
pub async fn serve(behavior: Behavior) -> (u16, Arc<Mutex<Vec<String>>>) {
    let (port, received, _) = serve_and_control(behavior).await;
    (port, received)
}

/// The last part can end the connection at any time.
pub async fn serve_and_control(
    behavior: Behavior,
) -> (u16, Arc<Mutex<Vec<String>>>, oneshot::Receiver<Handle>) {
    let (control, controlled) = oneshot::channel();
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
            let _ = control.send(session.handle());
            let _ = session.await;
        }
    });
    (port, received, controlled)
}
