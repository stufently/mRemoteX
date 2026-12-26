//! What a login is done with. A key is read and decrypted before the connection.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use russh::keys::{Error as KeyError, PrivateKey, decode_secret_key};
use secrecy::{ExposeSecret, SecretString};
use tokio::sync::Semaphore;
use tokio::task::{JoinError, spawn_blocking};

use crate::error::SshError;

/// No private key is this big. The path may lead to any file.
const MAX_KEY_FILE: u64 = 1024 * 1024;

/// Deriving a key from a passphrase takes as much memory as the key file asks for,
/// up to 1 GB. Many tabs may open the same key at once, so they take turns.
pub(super) static DECRYPTING: Semaphore = Semaphore::const_new(1);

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
pub(super) async fn one_at_a_time<T: Send + 'static>(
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
