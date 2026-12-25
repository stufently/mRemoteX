//! The content of `secrets.mrx`. It is on the disk only inside the encrypted file.

use std::io;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use mrx_core::{SecretId, Secrets};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize, Serializer};
use zeroize::Zeroizing;

use super::{VERSION, from_json, to_json};
use crate::error::{FileError, Place};

#[derive(Serialize)]
struct SecretsOut<'a> {
    version: u32,
    secrets: Vec<SecretOut<'a>>,
}

/// The value is base64 of its UTF-8. serde_json unescapes a text with a quote or a
/// backslash in a buffer that nobody wipes, and base64 has neither.
#[derive(Serialize)]
struct SecretOut<'a> {
    id: SecretId,
    #[serde(serialize_with = "as_base64")]
    value: &'a SecretString,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SecretsIn<'a> {
    #[allow(dead_code)] // Checked before.
    version: u32,
    #[serde(borrow)]
    secrets: Vec<SecretIn<'a>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SecretIn<'a> {
    id: SecretId,
    /// Borrowed, so that it is not copied.
    value: &'a str,
}

pub fn secrets_to_json(secrets: &Secrets) -> io::Result<Zeroizing<Vec<u8>>> {
    let secrets = secrets.iter().map(|(id, value)| SecretOut { id, value });
    to_json(&SecretsOut {
        version: VERSION,
        secrets: secrets.collect(),
    })
}

pub fn secrets_from_json(json: &[u8]) -> Result<Secrets, FileError> {
    let file: SecretsIn<'_> = from_json(json)?;
    let count = file.secrets.len();
    let read = |secret: SecretIn<'_>| Some((secret.id, from_base64(secret.value)?));
    let secrets: Option<Secrets> = file.secrets.into_iter().map(read).collect();
    secrets
        .filter(|secrets| secrets.iter().count() == count)
        .ok_or(FileError::Damaged(Place::Secrets))
}

fn as_base64<S: Serializer>(value: &&SecretString, to: S) -> Result<S::Ok, S::Error> {
    let text = Zeroizing::new(STANDARD.encode(value.expose_secret()));
    to.serialize_str(&text)
}

fn from_base64(text: &str) -> Option<SecretString> {
    // Never too short, and never grows.
    let mut bytes = Zeroizing::new(vec![0; text.len()]);
    let len = STANDARD.decode_slice(text, &mut bytes).ok()?;
    let value = str::from_utf8(bytes.get(..len)?).ok()?;
    Some(SecretString::from(value))
}
