//! What a login is done with. A key is read and decrypted before the connection.

use std::fs::File;
use std::future::pending;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use russh::keys::{Error as KeyError, PrivateKey, decode_secret_key};
use secrecy::{ExposeSecret, SecretString};
use tokio::sync::Semaphore;
use tokio::task::{JoinError, spawn_blocking};
use tokio::time::timeout;

use crate::error::SshError;
use crate::login::{LoginPrompt, LoginQuestion, Refused, ask_one};

/// No private key is this big. The path may lead to any file.
const MAX_KEY_FILE: u64 = 1024 * 1024;

/// Deriving a key from a passphrase takes as much memory as the key file asks for,
/// up to 1 GB. Many tabs may open the same key at once, so they take turns.
pub(super) static DECRYPTING: Semaphore = Semaphore::const_new(1);

/// How often a passphrase may be wrong before the key is given up.
const MAX_TRIES: usize = 3;

pub enum AuthMethod {
    /// `None`: the user is asked.
    Password(Option<SecretString>),
    /// OpenSSH, PEM or PuTTY (.ppk) private keys, tried in this order. The passphrase
    /// belongs to the first one and is never tried on another.
    KeyFiles {
        paths: Vec<PathBuf>,
        passphrase: Option<SecretString>,
    },
}

/// What a login begins with. A key is read and decrypted by now.
pub(crate) enum Credentials {
    Password(Option<SecretString>),
    Keys {
        /// At least one.
        keys: Vec<Arc<PrivateKey>>,
        /// Why the first of the other files gave no key.
        unusable: Option<SshError>,
    },
}

impl Credentials {
    /// `read_limit` is for each file.
    pub(crate) async fn load(
        auth: AuthMethod,
        prompt: &dyn LoginPrompt,
        read_limit: Duration,
    ) -> Result<Self, SshError> {
        let (paths, mut passphrase) = match auth {
            AuthMethod::Password(password) => return Ok(Self::Password(password)),
            AuthMethod::KeyFiles { paths, passphrase } => (paths, passphrase),
        };
        let mut keys = Vec::new();
        let mut unusable = None;
        for path in paths {
            // Gone after the first file, whether it was needed or not.
            let own_passphrase = passphrase.take();
            match load_key(path, own_passphrase, prompt, read_limit).await {
                Ok(key) => keys.push(key),
                Err(SshError::LoginCancelled) => return Err(SshError::LoginCancelled),
                Err(error) => {
                    unusable.get_or_insert(error);
                }
            }
        }
        if keys.is_empty() {
            return Err(unusable.unwrap_or(SshError::KeyFileUnreadable));
        }
        Ok(Self::Keys { keys, unusable })
    }
}

async fn load_key(
    path: PathBuf,
    mut passphrase: Option<SecretString>,
    prompt: &dyn LoginPrompt,
    read_limit: Duration,
) -> Result<Arc<PrivateKey>, SshError> {
    // The disk may be slow. Nobody waits for the file of another tab: it may be on a
    // dead network drive. Then the thread stays behind, nothing can stop it.
    let file = spawn_blocking({
        let path = path.clone();
        move || open_key(&path)
    });
    let file = timeout(read_limit, file)
        .await
        .map_err(|_| SshError::KeyFileTimeout)?;
    let text = match file.unwrap_or(Err(DECODER_PANICKED))? {
        KeyFile::Open(key) => return Ok(key),
        KeyFile::Encrypted(text) => Arc::new(text),
    };
    for tries in 0..MAX_TRIES {
        let passphrase = match passphrase.take() {
            Some(passphrase) => passphrase,
            None => {
                let question = LoginQuestion::Passphrase {
                    path: path.clone(),
                    retry: tries > 0,
                };
                ask_one(prompt, question, pending()).await?
            }
        };
        let text = text.clone();
        match one_at_a_time(&DECRYPTING, move || decrypt_key(&text, &passphrase)).await {
            Err(_) => return Err(DECODER_PANICKED),
            Ok(Err(SshError::WrongPassphrase)) => prompt.refused(Refused::Passphrase(&path)),
            Ok(result) => return result,
        }
    }
    Err(SshError::WrongPassphrase)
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
