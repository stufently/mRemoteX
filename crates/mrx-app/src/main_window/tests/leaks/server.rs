//! An SSH server that lets one password in, or nobody.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use russh::keys::key::safe_rng;
use russh::keys::{Algorithm, PrivateKey};
use russh::server::{Auth, ChannelOpenHandle, Config, Handler, Msg, Session, run_stream};
use russh::{Channel, ChannelId, MethodKind, MethodSet};
use tokio::net::TcpListener;
use tokio::runtime::Runtime;

use super::super::tmux::mark_in;
use super::SECRET;
use super::tmux::{CLIENT, answer};

pub struct Server {
    pub port: u16,
    received: Arc<Mutex<Vec<String>>>,
    _runtime: Runtime,
}

impl Server {
    /// Takes the secret, or nothing.
    pub fn start(lets_in: bool) -> Self {
        Self::with(lets_in.then_some(SECRET))
    }

    pub fn taking(password: &'static str) -> Self {
        Self::with(Some(password))
    }

    fn with(right: Option<&'static str>) -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let mut config = Config::default();
        config.keys = vec![PrivateKey::random(&mut safe_rng(), Algorithm::Ed25519).unwrap()];
        config.auth_rejection_time = Duration::ZERO;
        let config = Arc::new(config);
        let received = Arc::<Mutex<Vec<String>>>::default();
        let connection = Connection {
            right,
            received: received.clone(),
            script: None,
            client: None,
        };
        let listener = runtime.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
        let port = listener.local_addr().unwrap().port();
        runtime.spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let (config, connection) = (config.clone(), connection.clone());
                tokio::spawn(async move {
                    // A client that leaves early is no concern of the server.
                    if let Ok(session) = run_stream(config, stream, connection).await {
                        let _ = session.await;
                    }
                });
            }
        });
        Self {
            port,
            received,
            _runtime: runtime,
        }
    }

    /// How many passwords have come since the last time. All of them must be the right one:
    /// without it there is nothing that could leak.
    pub fn received(&self) -> usize {
        let received = self.passwords();
        assert!(received.iter().all(|password| password == SECRET));
        received.len()
    }

    /// Those since the last time.
    pub fn passwords(&self) -> Vec<String> {
        std::mem::take(&mut *self.received.lock().unwrap())
    }
}

/// Also after a wrong one, as sshd does.
fn try_a_password() -> Auth {
    Auth::Reject {
        proceed_with_methods: Some(MethodSet::from(&[MethodKind::Password][..])),
        partial_success: false,
    }
}

#[derive(Clone)]
struct Connection {
    right: Option<&'static str>,
    received: Arc<Mutex<Vec<String>>>,
    /// What `/bin/sh` reads.
    script: Option<(ChannelId, Vec<u8>)>,
    /// tmux runs here.
    client: Option<ChannelId>,
}

impl Handler for Connection {
    type Error = russh::Error;

    async fn auth_none(&mut self, _: &str) -> Result<Auth, Self::Error> {
        Ok(try_a_password())
    }

    async fn auth_password(&mut self, _: &str, password: &str) -> Result<Auth, Self::Error> {
        self.received.lock().unwrap().push(password.to_owned());
        Ok(match self.right == Some(password) {
            true => Auth::Accept,
            false => try_a_password(),
        })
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
        session.channel_success(channel)?;
        session.data(channel, &b"welcome"[..])
    }

    async fn data(
        &mut self,
        channel: ChannelId,
        data: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        match &mut self.script {
            Some((script, input)) if *script == channel => input.extend_from_slice(data),
            _ if self.client == Some(channel) => {
                self.client = None;
                session.exit_status_request(channel, 0)?;
                session.close(channel)?;
            }
            _ => {}
        }
        Ok(())
    }

    async fn channel_eof(
        &mut self,
        channel: ChannelId,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        if let Some((_, input)) = self.script.take_if(|(script, _)| *script == channel) {
            let output = answer(&String::from_utf8(input).unwrap());
            session.data(channel, output.stdout)?;
            session.extended_data(channel, 1, output.stderr)?;
            session.exit_status_request(channel, 0)?;
            session.close(channel)?;
        }
        Ok(())
    }

    /// The programs here are the secret, which shows itself and ends, a shell that knows one
    /// script, and tmux, after a greeting. Others get no answer.
    async fn exec_request(
        &mut self,
        channel: ChannelId,
        command: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        let text = String::from_utf8_lossy(command);
        if text == "/bin/sh" {
            self.script = Some((channel, Vec::new()));
            return session.channel_success(channel);
        }
        if text.contains("attach-session") {
            self.client = Some(channel);
            session.channel_success(channel)?;
            let mark = mark_in(&text);
            let line = format!("{SECRET}\r\n{mark}{CLIENT}\r\n");
            return session.data(
                channel,
                format!("{line}\x1b[?1049hthe screen of tmux").into_bytes(),
            );
        }
        if command != SECRET.as_bytes() {
            return Ok(());
        }
        session.channel_success(channel)?;
        session.data(channel, command.to_vec())?;
        session.exit_status_request(channel, 3)?;
        session.close(channel)
    }
}
