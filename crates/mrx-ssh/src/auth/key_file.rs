//! A file with a private key, and what else can be in it. No error shows anything of it.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use std::sync::Arc;

use russh::keys::{Error as KeyError, PrivateKey, decode_secret_key};
use secrecy::{ExposeSecret, SecretString};

use crate::error::SshError;

/// No private key is this big. The path may lead to any file.
const MAX_KEY_FILE: u64 = 1024 * 1024;
const BYTE_ORDER_MARK: char = '\u{feff}';

pub(super) enum KeyFile {
    Open(Arc<PrivateKey>),
    /// The text of the file.
    Encrypted(SecretString),
}

/// Reads the file. This derives nothing from a passphrase.
pub(super) fn open_key(path: &Path) -> Result<KeyFile, SshError> {
    decode_file(File::open(path).map_err(|_| SshError::KeyFileUnreadable)?)
}

pub(super) fn decode_file(file: File) -> Result<KeyFile, SshError> {
    let text = read_key_file(file).map_err(|error| match error.kind() {
        // All key formats are text, and this file is not.
        io::ErrorKind::InvalidData => SshError::KeyFileInvalid,
        _ => SshError::KeyFileUnreadable,
    })?;
    decode_text(text)
}

pub(super) fn decode_text(text: SecretString) -> Result<KeyFile, SshError> {
    if is_old_encryption(text.expose_secret()) {
        return Err(SshError::KeyFileOldEncryption);
    }
    // Without the passphrase first: then an error of the second try can only be
    // about the passphrase, and a key without one ignores it.
    match decode_secret_key(text.expose_secret(), None) {
        Ok(key) => Ok(KeyFile::Open(Arc::new(key))),
        Err(KeyError::KeyIsEncrypted) => Ok(KeyFile::Encrypted(text)),
        // Formats for which russh reports the missing passphrase in other ways.
        Err(_) if has_encryption_header(text.expose_secret()) => Ok(KeyFile::Encrypted(text)),
        Err(_) if is_public(text.expose_secret()) => Err(SshError::KeyFilePublic),
        Err(_) => Err(SshError::KeyFileInvalid),
    }
}

pub(super) fn decrypt_key(
    text: &SecretString,
    passphrase: &SecretString,
) -> Result<Arc<PrivateKey>, SshError> {
    decode_secret_key(text.expose_secret(), Some(passphrase.expose_secret()))
        .map(Arc::new)
        .map_err(|_| SshError::WrongPassphrase)
}

fn read_key_file(file: File) -> io::Result<SecretString> {
    let mut text = String::new();
    file.take(MAX_KEY_FILE).read_to_string(&mut text)?;
    // Editors of Windows put it there.
    if text.starts_with(BYTE_ORDER_MARK) {
        text.remove(0);
    }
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

/// An EC key in PEM with a passphrase. russh finds every passphrase wrong.
fn is_old_encryption(text: &str) -> bool {
    let has = |start| text.lines().any(|line| line.starts_with(start));
    has("-----BEGIN EC PRIVATE KEY-----") && has("Proc-Type: 4,ENCRYPTED")
}

/// One line of OpenSSH, or a block of another program.
fn is_public(text: &str) -> bool {
    let first = text.trim_start().lines().next().unwrap_or_default();
    if let "---- BEGIN SSH2 PUBLIC KEY ----" | "-----BEGIN PUBLIC KEY-----" = first.trim_end() {
        return true;
    }
    let mut words = first.split_whitespace();
    let kind = words.next().unwrap_or_default();
    // The data begins with the length of the name of the kind.
    ["ssh-", "ecdsa-", "sk-"]
        .iter()
        .any(|start| kind.starts_with(start))
        && words.next().is_some_and(|data| data.starts_with("AAAA"))
}
