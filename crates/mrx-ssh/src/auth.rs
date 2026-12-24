//! Login with a private key, a password or keyboard-interactive.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use russh::client::{AuthResult, Handle, Handler, KeyboardInteractiveAuthResponse, Prompt};
use russh::keys::{Error as KeyError, PrivateKey, PrivateKeyWithHashAlg, decode_secret_key};
use russh::{MethodKind, MethodSet};
use secrecy::{ExposeSecret, SecretString};
use tokio::sync::Semaphore;
use tokio::task::{JoinError, spawn_blocking};

use crate::error::SshError;

/// No private key is this big. The path may lead to any file.
const MAX_KEY_FILE: u64 = 1024 * 1024;

/// Deriving a key from a passphrase takes as much memory as the key file asks for,
/// up to 1 GB. Many tabs may open the same key at once, so they take turns.
static DECRYPTING: Semaphore = Semaphore::const_new(1);

pub enum AuthMethod {
    Password(SecretString),
    /// An OpenSSH, PEM or PuTTY (.ppk) private key.
    KeyFile {
        path: PathBuf,
        passphrase: Option<SecretString>,
    },
}

/// What is sent to the server. A key is read and decrypted by now.
pub(crate) enum Credentials {
    Password(SecretString),
    Key(Arc<PrivateKey>),
}

impl Credentials {
    pub(crate) async fn load(auth: AuthMethod) -> Result<Self, SshError> {
        match auth {
            AuthMethod::Password(password) => Ok(Self::Password(password)),
            AuthMethod::KeyFile { path, passphrase } => {
                // The disk may be slow. Nobody waits for the file of another tab: it
                // may be on a dead network drive.
                let file = spawn_blocking(move || open_key(&path));
                let key = match file.await.unwrap_or(Err(DECODER_PANICKED))? {
                    KeyFile::Open(key) => key,
                    KeyFile::Encrypted(text) => {
                        let passphrase = passphrase.ok_or(SshError::WrongPassphrase)?;
                        one_at_a_time(&DECRYPTING, move || decrypt_key(&text, &passphrase))
                            .await
                            .unwrap_or(Err(DECODER_PANICKED))?
                    }
                };
                Ok(Self::Key(key))
            }
        }
    }
}

const DECODER_PANICKED: SshError = SshError::KeyFileInvalid;

/// Runs the work on a thread for blocking calls when it is its turn.
async fn one_at_a_time<T: Send + 'static>(
    turns: &'static Semaphore,
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, JoinError> {
    // Never an error: nobody closes the semaphore.
    let turn = turns.acquire().await;
    spawn_blocking(move || {
        // It belongs to the work and not to the caller: when a tab is closed, its
        // work goes on and still needs the memory.
        let _turn = turn;
        work()
    })
    .await
}

enum KeyFile {
    Open(Arc<PrivateKey>),
    /// The text of the file.
    Encrypted(SecretString),
}

/// Reads the file. This derives nothing from a passphrase.
fn open_key(path: &Path) -> Result<KeyFile, SshError> {
    let text = read_key_file(path).map_err(|error| match error.kind() {
        // All key formats are text, and this file is not.
        io::ErrorKind::InvalidData => SshError::KeyFileInvalid,
        _ => SshError::KeyFileUnreadable,
    })?;
    // Without the passphrase first: then an error of the second try can only be
    // about the passphrase, and a key without one ignores it.
    match decode_secret_key(text.expose_secret(), None) {
        Ok(key) => Ok(KeyFile::Open(Arc::new(key))),
        Err(KeyError::KeyIsEncrypted) => Ok(KeyFile::Encrypted(text)),
        // Formats for which russh reports the missing passphrase in other ways.
        Err(_) if has_encryption_header(text.expose_secret()) => Ok(KeyFile::Encrypted(text)),
        Err(_) => Err(SshError::KeyFileInvalid),
    }
}

fn decrypt_key(
    text: &SecretString,
    passphrase: &SecretString,
) -> Result<Arc<PrivateKey>, SshError> {
    decode_secret_key(text.expose_secret(), Some(passphrase.expose_secret()))
        .map(Arc::new)
        .map_err(|_| SshError::WrongPassphrase)
}

fn read_key_file(path: &Path) -> io::Result<SecretString> {
    let mut text = String::new();
    File::open(path)?
        .take(MAX_KEY_FILE)
        .read_to_string(&mut text)?;
    Ok(text.into())
}

fn has_encryption_header(text: &str) -> bool {
    text.lines().any(|line| {
        line.trim_end() == "-----BEGIN ENCRYPTED PRIVATE KEY-----"
            || line
                .strip_prefix("Encryption: ")
                .is_some_and(|cipher| cipher.trim_end() != "none")
    })
}

pub(crate) async fn log_in<H: Handler>(
    server: &mut Handle<H>,
    user: &str,
    credentials: Credentials,
) -> Result<(), SshError> {
    let result = match credentials {
        Credentials::Key(key) => {
            let hash = if key.algorithm().is_rsa() {
                // No answer about the algorithms: SHA-512 is what all but very
                // old servers accept.
                let best = server.best_supported_rsa_hash().await.map_err(lost)?;
                best.unwrap_or(Some(russh::keys::HashAlg::Sha512))
            } else {
                None
            };
            let key = PrivateKeyWithHashAlg::new(key, hash);
            server.authenticate_publickey(user, key).await
        }
        Credentials::Password(password) => {
            // Ask for the methods first: the password goes out only once, so it
            // must not be spent on a method that the server does not have.
            let methods = match server.authenticate_none(user).await.map_err(lost)? {
                AuthResult::Success => return Ok(()),
                AuthResult::Failure {
                    remaining_methods, ..
                } => remaining_methods,
            };
            if methods.contains(&MethodKind::Password) {
                server
                    .authenticate_password(user, password.expose_secret())
                    .await
            } else if methods.contains(&MethodKind::KeyboardInteractive) {
                return keyboard_interactive(server, user, password).await;
            } else {
                return Err(refused(server, &methods, false));
            }
        }
    };
    match result.map_err(lost)? {
        AuthResult::Success => Ok(()),
        AuthResult::Failure {
            remaining_methods,
            partial_success,
        } => Err(refused(server, &remaining_methods, partial_success)),
    }
}

async fn keyboard_interactive<H: Handler>(
    server: &mut Handle<H>,
    user: &str,
    password: SecretString,
) -> Result<(), SshError> {
    let mut password = Some(password);
    let mut response = server
        .authenticate_keyboard_interactive_start(user, None)
        .await
        .map_err(lost)?;
    loop {
        let prompts = match response {
            KeyboardInteractiveAuthResponse::Success => return Ok(()),
            KeyboardInteractiveAuthResponse::Failure {
                remaining_methods,
                partial_success,
            } => return Err(refused(server, &remaining_methods, partial_success)),
            KeyboardInteractiveAuthResponse::InfoRequest { prompts, .. } => prompts,
        };
        let answers = match prompts.as_slice() {
            [] => Vec::new(),
            [
                Prompt {
                    prompt,
                    echo: false,
                },
            ] if is_password_prompt(prompt) => match password.take() {
                Some(password) => vec![password.expose_secret().to_owned()],
                // The same question again: the first answer was wrong.
                None => return Err(SshError::AuthFailed),
            },
            _ => return Err(SshError::UnsupportedPrompt),
        };
        response = server
            .authenticate_keyboard_interactive_respond(answers)
            .await
            .map_err(lost)?;
    }
}

fn lost(error: russh::Error) -> SshError {
    SshError::protocol(&error)
}

fn refused<H: Handler>(
    server: &Handle<H>,
    remaining: &MethodSet,
    partial_success: bool,
) -> SshError {
    if partial_success {
        // Right so far, but the server wants a second factor.
        SshError::UnsupportedPrompt
    } else if remaining.is_empty() && server.is_closed() {
        // This is how russh reports a connection that broke during the login.
        SshError::ConnectionLost
    } else {
        SshError::AuthFailed
    }
}

/// Is this a question for the password of the account? A one-time code or a new
/// password must not be answered with it, so only known texts count.
pub(crate) fn is_password_prompt(prompt: &str) -> bool {
    let prompt = prompt.trim().to_lowercase();
    let prompt = prompt.strip_suffix(':').unwrap_or(&prompt);
    let is_account =
        |text: &str| text.contains('@') && !text.contains(|c: char| c.is_whitespace() || c == ':');
    matches!(prompt, "password" | "пароль")
        // OpenSSH.
        || prompt.strip_suffix("'s password").is_some_and(is_account)
        // PAM of FreeBSD.
        || prompt.strip_prefix("password for ").is_some_and(is_account)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use tokio::runtime::Handle;
    use tokio::sync::{mpsc, oneshot};
    use tokio::time::{sleep, timeout};

    use super::*;
    use crate::{
        ConnectRequest, HostKeyPrompt, HostKeyQuestion, HostKeyStore, PtySize, SessionEvent,
        SessionHandle, SessionSink, Timeouts, spawn_session,
    };

    const PATIENCE: Duration = Duration::from_secs(20);

    #[tokio::test(flavor = "multi_thread")]
    async fn only_one_key_is_decrypted_at_a_time() {
        static TURNS: Semaphore = Semaphore::const_new(1);
        let running = Arc::new(AtomicUsize::new(0));
        let tabs = [(); 10].map(|()| {
            let running = running.clone();
            tokio::spawn(one_at_a_time(&TURNS, move || {
                let others = running.fetch_add(1, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(20));
                running.fetch_sub(1, Ordering::SeqCst);
                others
            }))
        });
        for tab in tabs {
            assert_eq!(tab.await.unwrap().unwrap(), 0);
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn closed_and_broken_tabs_give_their_turn_away() {
        static TURNS: Semaphore = Semaphore::const_new(1);
        let (started, has_started) = oneshot::channel();
        let (finish, may_finish) = std::sync::mpsc::channel::<()>();
        let closed = tokio::spawn(one_at_a_time(&TURNS, move || {
            started.send(()).unwrap();
            let _ = may_finish.recv();
        }));
        has_started.await.unwrap();
        let closed_in_the_queue = tokio::spawn(one_at_a_time(&TURNS, || ()));
        let next = tokio::spawn(one_at_a_time(&TURNS, || 7));
        sleep(Duration::from_millis(100)).await;
        closed.abort();
        closed_in_the_queue.abort();
        sleep(Duration::from_millis(100)).await;
        assert!(!next.is_finished(), "the work of the closed tab still runs");
        finish.send(()).unwrap();
        assert_eq!(timeout(PATIENCE, next).await.unwrap().unwrap().unwrap(), 7);

        let broken = one_at_a_time(&TURNS, || panic!("a bug in the decoder")).await;
        assert!(broken.is_err());
        let next = timeout(PATIENCE, one_at_a_time(&TURNS, || 8)).await;
        assert_eq!(next.unwrap().unwrap(), 8);
    }

    struct Events(mpsc::UnboundedSender<SessionEvent>);

    impl SessionSink for Events {
        fn on_output(&mut self, _: &[u8]) -> Vec<u8> {
            Vec::new()
        }

        fn on_event(&mut self, event: SessionEvent) {
            let _ = self.0.send(event);
        }
    }

    struct NoAnswer;

    impl HostKeyPrompt for NoAnswer {
        fn ask(&self, _: HostKeyQuestion) -> oneshot::Receiver<bool> {
            oneshot::channel().1
        }
    }

    /// Opens a tab with a key file. The server is never reached.
    fn open_tab(
        path: &Path,
        keys: &Arc<HostKeyStore>,
    ) -> (SessionHandle, mpsc::UnboundedReceiver<SessionEvent>) {
        let limit = Duration::from_millis(50);
        let request = ConnectRequest {
            host: "127.0.0.1".to_owned(),
            port: 9,
            user: "mrx".to_owned(),
            auth: AuthMethod::KeyFile {
                path: path.to_owned(),
                passphrase: Some("open sesame".into()),
            },
            size: PtySize { cols: 80, rows: 24 },
            timeouts: Timeouts {
                tcp: limit,
                handshake: limit,
                save: limit,
                auth: limit,
            },
        };
        let (sender, events) = mpsc::unbounded_channel();
        let sink = Box::new(Events(sender));
        let prompt = Arc::new(NoAnswer);
        let handle = spawn_session(&Handle::current(), request, keys.clone(), prompt, sink);
        (handle, events)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn waiting_for_the_key_of_another_tab_is_no_timeout() {
        let dir = tempfile::tempdir().unwrap();
        let keys = Arc::new(HostKeyStore::open(dir.path().join("host_keys.json")).unwrap());
        let path = dir.path().join("key.ppk");
        // Looks encrypted, and no passphrase opens it.
        std::fs::write(&path, "Encryption: aes256-cbc\n").unwrap();

        let other_tab = DECRYPTING.acquire().await.unwrap();
        let (closed, mut closed_events) = open_tab(&path, &keys);
        let (_waiting, mut events) = open_tab(&path, &keys);
        sleep(Duration::from_millis(500)).await;
        assert!(closed_events.try_recv().is_err() && events.try_recv().is_err());

        closed.close();
        let event = timeout(Duration::from_secs(1), closed_events.recv()).await;
        assert!(
            matches!(event, Ok(Some(SessionEvent::Closed { exit_status: None }))),
            "{event:?}"
        );
        // A file is read without waiting.
        let (_unreadable, mut unreadable_events) = open_tab(&dir.path().join("missing"), &keys);
        let event = timeout(PATIENCE, unreadable_events.recv()).await;
        assert!(
            matches!(
                event,
                Ok(Some(SessionEvent::Failed(SshError::KeyFileUnreadable)))
            ),
            "{event:?}"
        );
        assert!(events.try_recv().is_err());

        drop(other_tab);
        let event = timeout(PATIENCE, events.recv()).await;
        assert!(
            matches!(
                event,
                Ok(Some(SessionEvent::Failed(SshError::WrongPassphrase)))
            ),
            "{event:?}"
        );
    }

    #[test]
    fn password_prompt_rules() {
        for prompt in [
            "Password: ",
            "Password:",
            "mrx@host's password:",
            "Password for mrx@host:",
            "Пароль:",
        ] {
            assert!(is_password_prompt(prompt), "{prompt:?}");
        }
        for prompt in [
            "Verification code:",
            "One-time password (OATH):",
            "New password:",
            "Current password:",
            "Password + token:",
            "New user@host's password:",
            "Password for the token:",
            "",
            ":",
        ] {
            assert!(!is_password_prompt(prompt), "{prompt:?}");
        }
    }
}
