//! The way to the server: TCP, the key exchange and the check of the host key.

mod deadline;
mod stream;
#[cfg(test)]
mod tests;

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use russh::client::{Config, Handle, Handler, connect_stream};
use russh::keys::{PublicKey, PublicKeyOrCertificate};
use tokio::net::TcpStream;
use tokio_util::sync::CancellationToken;

use crate::error::{SshError, printable};
use crate::hostkey::{HostId, HostKeyError, HostKeyStatus, HostKeyStore, fingerprint};
use crate::session::{HostKeyPrompt, HostKeyQuestion, Timeouts};
pub(crate) use deadline::Deadline;
use stream::EndingStream;

const KEEPALIVE: Duration = Duration::from_secs(30);

pub(crate) struct Connector {
    pub(crate) host: HostId,
    pub(crate) keys: Arc<HostKeyStore>,
    pub(crate) prompt: Arc<dyn HostKeyPrompt>,
    pub(crate) timeouts: Timeouts,
    pub(crate) deadline: Deadline,
    /// Ends the connection, whatever russh is doing.
    pub(crate) end: CancellationToken,
}

impl Connector {
    pub(crate) async fn connect(self) -> Result<Handle<ServerCheck>, SshError> {
        self.deadline.set(self.timeouts.tcp);
        let stream = TcpStream::connect((self.host.host(), self.host.port()))
            .await
            .map_err(|error| SshError::network(&error))?;
        // Only a delay on slow links if this fails.
        let _ = stream.set_nodelay(true);

        self.deadline.set(self.timeouts.handshake);
        let stream = EndingStream::new(stream, &self.end);
        let mut config = Config::default();
        config.keepalive_interval = Some(KEEPALIVE);
        let refusal = Refusal::default();
        let check = ServerCheck {
            connector: self,
            refusal: refusal.clone(),
        };
        connect_stream(Arc::new(config), stream, check)
            .await
            .map_err(|error| refusal.take().unwrap_or(SshError::protocol(&error)))
    }
}

/// The reason for refusing a host key. russh may lose it: if the connection
/// breaks at the same time, it reports that instead.
#[derive(Clone, Default)]
struct Refusal(Arc<Mutex<Option<SshError>>>);

impl Refusal {
    fn set(&self, error: SshError) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(error);
    }

    fn take(&self) -> Option<SshError> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

pub(crate) struct ServerCheck {
    connector: Connector,
    refusal: Refusal,
}

impl Handler for ServerCheck {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        presented: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let verdict = match presented {
            PublicKeyOrCertificate::PublicKey { key, .. } => self.connector.check(key).await,
            // Nobody here can tell which authorities to trust.
            PublicKeyOrCertificate::Certificate(_) => Err(SshError::HostKeyRejected),
        };
        match verdict {
            Ok(()) => Ok(true),
            Err(error) => {
                self.refusal.set(error);
                Ok(false)
            }
        }
    }
}

impl Connector {
    async fn check(&self, key: &PublicKey) -> Result<(), SshError> {
        match self.keys.check(&self.host, key) {
            HostKeyStatus::Trusted => return Ok(()),
            HostKeyStatus::Changed { old_fingerprint } => {
                return Err(changed(old_fingerprint, key));
            }
            HostKeyStatus::Unknown => {}
        }

        self.deadline.clear();
        let question = HostKeyQuestion {
            host: self.host.clone(),
            algorithm: printable(key.algorithm().as_str()),
            fingerprint: fingerprint(key),
        };
        let agreed = tokio::select! {
            biased;
            () = self.end.cancelled() => false,
            // A prompt that went away without an answer did not agree.
            answer = self.prompt.ask(question) => answer.unwrap_or(false),
        };
        if !agreed {
            return Err(SshError::HostKeyRejected);
        }
        self.save(key).await?;
        self.deadline.set(self.timeouts.handshake);
        Ok(())
    }

    async fn save(&self, key: &PublicKey) -> Result<(), SshError> {
        let (host, new_key) = (self.host.clone(), key.clone());
        let trust = move |keys: &HostKeyStore| keys.trust(&host, &new_key);
        let saved = self.keys.clone().in_turn(self.timeouts.save, trust);
        saved.await.map_err(|error| match error {
            HostKeyError::Changed { old_fingerprint } => changed(old_fingerprint, key),
            error => SshError::not_saved(&error),
        })
    }
}

fn changed(old: String, key: &PublicKey) -> SshError {
    SshError::HostKeyChanged {
        old,
        new: fingerprint(key),
    }
}
