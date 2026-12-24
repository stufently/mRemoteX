//! Login with a private key, a password or keyboard-interactive.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use russh::client::{AuthResult, Handle, Handler, KeyboardInteractiveAuthResponse, Prompt};
use russh::keys::{Error as KeyError, PrivateKey, PrivateKeyWithHashAlg, decode_secret_key};
use russh::{MethodKind, MethodSet};
use secrecy::{ExposeSecret, SecretString};
use tokio::task::spawn_blocking;

use crate::error::SshError;

/// No private key is this big. The path may lead to any file.
const MAX_KEY_FILE: u64 = 1024 * 1024;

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
            // The disk may be slow, and so is deriving a key from a passphrase.
            AuthMethod::KeyFile { path, passphrase } => {
                spawn_blocking(move || load_key(&path, passphrase.as_ref()))
                    .await
                    // The decoder panicked.
                    .unwrap_or(Err(SshError::KeyFileInvalid))
                    .map(|key| Self::Key(Arc::new(key)))
            }
        }
    }
}

fn load_key(path: &Path, passphrase: Option<&SecretString>) -> Result<PrivateKey, SshError> {
    let text = read_key_file(path).map_err(|error| match error.kind() {
        // All key formats are text, and this file is not.
        io::ErrorKind::InvalidData => SshError::KeyFileInvalid,
        _ => SshError::KeyFileUnreadable,
    })?;
    let text = text.expose_secret();
    // Without the passphrase first: then an error of the second try can only be
    // about the passphrase, and a key without one ignores it.
    match decode_secret_key(text, None) {
        Ok(key) => Ok(key),
        Err(KeyError::KeyIsEncrypted) => decrypt_key(text, passphrase),
        // Formats for which russh reports the missing passphrase in other ways.
        Err(_) if has_encryption_header(text) => decrypt_key(text, passphrase),
        Err(_) => Err(SshError::KeyFileInvalid),
    }
}

fn decrypt_key(text: &str, passphrase: Option<&SecretString>) -> Result<PrivateKey, SshError> {
    let passphrase = passphrase.ok_or(SshError::WrongPassphrase)?;
    decode_secret_key(text, Some(passphrase.expose_secret())).map_err(|_| SshError::WrongPassphrase)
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
    use super::*;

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
