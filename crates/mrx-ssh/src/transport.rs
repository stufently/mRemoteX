//! The way to the server: TCP, the key exchange and the check of the host key.

use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use std::time::Duration;

use russh::client::{Config, Handle, Handler, connect_stream};
use russh::keys::{PublicKey, PublicKeyOrCertificate};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio::sync::watch;
use tokio::task::spawn_blocking;
use tokio::time::{Instant, sleep_until, timeout};
use tokio_util::sync::{CancellationToken, WaitForCancellationFutureOwned};

use crate::error::{SshError, printable};
use crate::hostkey::{HostId, HostKeyError, HostKeyStatus, HostKeyStore, fingerprint};
use crate::session::{HostKeyPrompt, HostKeyQuestion, Timeouts};

const KEEPALIVE: Duration = Duration::from_secs(30);

/// When the current phase of the connection must be over. There is no limit
/// while a human decides about a host key.
#[derive(Clone)]
pub(crate) struct Deadline(watch::Sender<Option<Instant>>);

impl Deadline {
    pub(crate) fn none() -> Self {
        Self(watch::Sender::new(None))
    }

    pub(crate) fn set(&self, limit: Duration) {
        self.0.send_replace(Instant::now().checked_add(limit));
    }

    pub(crate) fn clear(&self) {
        self.0.send_replace(None);
    }

    pub(crate) async fn passed(&self) {
        let mut deadline = self.0.subscribe();
        loop {
            let at = *deadline.borrow_and_update();
            let sleep = async {
                match at {
                    Some(at) => sleep_until(at).await,
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                biased;
                // Never an error: self holds a sender.
                _ = deadline.changed() => {}
                () = sleep => return,
            }
        }
    }
}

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
        let stream = EndingStream {
            stream,
            token: self.end.clone(),
            end: Box::pin(self.end.clone().cancelled_owned()),
        };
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

    /// Nothing can stop a thread that waits for a dead disk. After the time limit it
    /// goes on alone and keeps its turn, and the key is trusted if it succeeds.
    async fn save(&self, key: &PublicKey) -> Result<(), SshError> {
        let (keys, host, new_key) = (self.keys.clone(), self.host.clone(), key.clone());
        let saving = async {
            // Never an error: nobody closes the semaphore.
            let turn = keys.saving.clone().acquire_owned().await;
            let work = move || {
                let _turn = turn;
                keys.trust(&host, &new_key)
            };
            spawn_blocking(work).await
        };
        let reason = match timeout(self.timeouts.save, saving).await {
            Ok(Ok(Ok(()))) => return Ok(()),
            Ok(Ok(Err(HostKeyError::Changed { old_fingerprint }))) => {
                return Err(changed(old_fingerprint, key));
            }
            Ok(Ok(Err(error))) => return Err(SshError::not_saved(&error)),
            // Never the text of a panic: it may hold data.
            Ok(Err(_)) => "internal error",
            Err(_) => "the disk did not answer in time, it may still save the key later",
        };
        Err(SshError::HostKeyNotSaved(reason.to_owned()))
    }
}

fn changed(old: String, key: &PublicKey) -> SshError {
    SshError::HostKeyChanged {
        old,
        new: fingerprint(key),
    }
}

/// A TCP stream that fails once `end` is cancelled. russh drives the connection
/// in a task of its own, which would otherwise wait for a silent server forever.
struct EndingStream {
    stream: TcpStream,
    token: CancellationToken,
    end: Pin<Box<WaitForCancellationFutureOwned>>,
}

impl EndingStream {
    fn check(&mut self, cx: &mut Context<'_>) -> io::Result<()> {
        if self.token.is_cancelled() || self.end.as_mut().poll(cx).is_ready() {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        Ok(())
    }
}

impl AsyncRead for EndingStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        self.check(cx)?;
        Pin::new(&mut self.stream).poll_read(cx, buf)
    }
}

impl AsyncWrite for EndingStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        self.check(cx)?;
        Pin::new(&mut self.stream).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.check(cx)?;
        Pin::new(&mut self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use russh::keys::Certificate;
    use tokio::sync::oneshot;

    use super::*;

    // Made by ssh-keygen with throwaway keys.
    const HOST_CERTIFICATE: &str = "ssh-ed25519-cert-v01@openssh.com AAAAIHNzaC1lZDI1NTE5LWNlcnQtdjAxQG9wZW5zc2guY29tAAAAIMirXcRI8XbeuNYFJNlRV4dfxjVRmDyMPgIXVxuZ2bM8AAAAIL0wwbp4pyG8ufoceWIKWRyex8+9MQr8kmthbtfX2kzVAAAAAAAAAAAAAAACAAAABHRlc3QAAAAKAAAABndlYi0wMQAAAAAAAAAA//////////8AAAAAAAAAAAAAAAAAAAAzAAAAC3NzaC1lZDI1NTE5AAAAIKZwvgRVb8tR/V0+fwP3mwA7a06eLjKsIjHXIo6lF49DAAAAUwAAAAtzc2gtZWQyNTUxOQAAAEDg7W9w9DxyQ9f28Rf8ki1kOuBtInHx1TLdp7C8zOQMr9YrB9tN/YvCHbAwUkUOGrz+hRUqZbDWxkjgKQ+efFoA host.pub";

    struct TrustAll;

    impl HostKeyPrompt for TrustAll {
        fn ask(&self, _: HostKeyQuestion) -> oneshot::Receiver<bool> {
            let (answer, receiver) = oneshot::channel();
            let _ = answer.send(true);
            receiver
        }
    }

    fn connector(port: u16, keys: &Arc<HostKeyStore>) -> Connector {
        Connector {
            host: HostId::new("web-01", port),
            keys: keys.clone(),
            prompt: Arc::new(TrustAll),
            timeouts: Timeouts {
                save: Duration::from_millis(200),
                ..Timeouts::default()
            },
            deadline: Deadline::none(),
            end: CancellationToken::new(),
        }
    }

    #[tokio::test]
    async fn host_certificate_is_refused_without_a_question() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("host_keys.json");
        let refusal = Refusal::default();
        let keys = Arc::new(HostKeyStore::open(path.clone()).unwrap());
        let mut check = ServerCheck {
            connector: connector(22, &keys),
            refusal: refusal.clone(),
        };
        let certificate = Certificate::from_openssh(HOST_CERTIFICATE).unwrap();
        let accepted = check.check_server_key(&certificate.into()).await.unwrap();
        assert!(!accepted);
        assert!(matches!(refusal.take(), Some(SshError::HostKeyRejected)));
        assert!(!path.exists(), "nothing is trusted");
    }

    #[cfg(unix)]
    mod dead_disk {
        use std::fs::{self, File};
        use std::io::Write;
        use std::path::PathBuf;
        use std::process::Command;

        use tokio::time::{sleep, timeout};

        use super::*;

        const KEY: &str =
            "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGpnSqGzP4EPyUDUUowHRP8st1P1BC/dpHI+wYwZiXo+";
        const PATIENCE: Duration = Duration::from_secs(10);

        /// Reading this file waits until somebody writes to it.
        struct Pipe(PathBuf);

        impl Pipe {
            fn new(path: PathBuf) -> Self {
                let made = Command::new("mkfifo").arg(&path).status().unwrap();
                assert!(made.success());
                Self(path)
            }

            fn open(&self) -> File {
                // Open for both, because this never waits.
                let mut options = File::options();
                options.read(true).write(true).open(&self.0).unwrap()
            }
        }

        impl Drop for Pipe {
            /// A failed test must end too: the runtime waits for its threads.
            fn drop(&mut self) {
                let _wakes_the_reader = self.open();
                let _ = fs::remove_file(&self.0);
            }
        }

        /// In a task of its own, so that the test sees when it hangs.
        async fn check(port: u16, keys: &Arc<HostKeyStore>) -> Result<(), SshError> {
            let connector = connector(port, keys);
            let key = PublicKey::from_openssh(KEY).unwrap();
            let task = tokio::spawn(async move { connector.check(&key).await });
            timeout(PATIENCE, task).await.expect("it hangs").unwrap()
        }

        fn is_trusted(port: u16, keys: &HostKeyStore) -> bool {
            let key = PublicKey::from_openssh(KEY).unwrap();
            keys.check(&HostId::new("web-01", port), &key) == HostKeyStatus::Trusted
        }

        #[test]
        fn a_save_that_hangs_holds_up_no_other_tab() {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .max_blocking_threads(2)
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async {
                let dir = tempfile::tempdir().unwrap();
                let path = dir.path().join("host_keys.json");
                let keys = Arc::new(HostKeyStore::open(path.clone()).unwrap());
                check(1, &keys).await.unwrap();
                fs::remove_file(&path).unwrap();
                let pipe = Pipe::new(path.clone());

                for port in 2..=4 {
                    match check(port, &keys).await {
                        Err(SshError::HostKeyNotSaved(reason)) => {
                            assert!(reason.contains("in time"), "{reason}");
                        }
                        result => panic!("{port}: {result:?}"),
                    }
                    // A known host needs no disk.
                    check(1, &keys).await.unwrap();
                    assert!(!is_trusted(port, &keys), "{port} is not saved yet");
                }
                // Sooner than a second save would give up waiting for the file lock.
                let soon = Duration::from_secs(2);
                let other_work = timeout(soon, spawn_blocking(|| ())).await;
                other_work.expect("more than one thread hangs").unwrap();

                // The disk is back, and the first save goes on.
                let empty = br#"{"version":1,"hosts":[]}"#;
                pipe.open().write_all(empty).unwrap();
                let saved = async {
                    while !is_trusted(2, &keys) {
                        sleep(Duration::from_millis(5)).await;
                    }
                };
                timeout(PATIENCE, saved).await.expect("a late success");
                let file = HostKeyStore::open(path.clone()).unwrap();
                for port in 1..=4 {
                    // The others gave up before their turn.
                    assert_eq!(is_trusted(port, &keys), port <= 2, "{port}");
                    assert_eq!(is_trusted(port, &file), port <= 2, "{port}");
                }
                check(5, &keys).await.unwrap();
                assert!(is_trusted(5, &HostKeyStore::open(path).unwrap()));
            });
        }
    }
}
