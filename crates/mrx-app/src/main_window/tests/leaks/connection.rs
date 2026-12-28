//! What the SSH server of the tests answers.

use std::sync::{Arc, Mutex};

use russh::server::{Auth, ChannelOpenHandle, Handler, Msg, Session};
use russh::{Channel, ChannelId, MethodKind, MethodSet};

use super::super::tmux::mark_in;
use super::SECRET;
use super::tmux::{CLIENT, answer};

/// Also after a wrong one, as sshd does.
fn try_a_password() -> Auth {
    Auth::Reject {
        proceed_with_methods: Some(MethodSet::from(&[MethodKind::Password][..])),
        partial_success: false,
    }
}

#[derive(Clone)]
pub struct Connection {
    right: Option<&'static str>,
    received: Arc<Mutex<Vec<String>>>,
    /// What `/bin/sh` reads.
    script: Option<(ChannelId, Vec<u8>)>,
    /// tmux runs here.
    client: Option<ChannelId>,
}

impl Connection {
    /// Passwords go into `received`, and only the right one lets in.
    pub fn new(right: Option<&'static str>, received: Arc<Mutex<Vec<String>>>) -> Self {
        Self {
            right,
            received,
            script: None,
            client: None,
        }
    }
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
