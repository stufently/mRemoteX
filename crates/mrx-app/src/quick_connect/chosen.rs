//! What the user has typed, and what the last field means.

use std::path::PathBuf;

use mrx_ssh::AuthMethod;
use secrecy::{ExposeSecret as _, SecretString};

/// None: the login is with a password.
pub(super) fn key_path(text: &str) -> Option<PathBuf> {
    // "Copy as path" in the Windows Explorer puts the path in quotes.
    let path = text.trim().trim_matches('"');
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// What the user has typed. No `Debug`: there is a secret in it.
pub struct Chosen {
    pub user: String,
    pub key_file: Option<PathBuf>,
    secret: SecretString,
    pub to_tree: bool,
}

impl Chosen {
    /// None: no user. With a key file the secret is its passphrase. An empty one is asked for
    /// when the login needs it.
    pub(super) fn new(
        user: &str,
        key_file: &str,
        secret: SecretString,
        to_tree: bool,
    ) -> Option<Self> {
        let user = user.trim();
        (!user.is_empty()).then(|| Self {
            user: user.to_owned(),
            key_file: key_path(key_file),
            secret,
            to_tree,
        })
    }

    pub fn auth(&self) -> AuthMethod {
        let secret = (!self.secret.expose_secret().is_empty()).then(|| self.secret.clone());
        match &self.key_file {
            Some(path) => AuthMethod::KeyFiles {
                paths: vec![path.clone()],
                passphrase: secret,
            },
            None => AuthMethod::Password(secret),
        }
    }
}

#[cfg(test)]
mod tests;
