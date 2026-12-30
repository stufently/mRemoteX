//! The content of `vault.mrx`: all the other files in one. It is on the disk only inside
//! the encrypted file.

use std::collections::BTreeMap;
use std::io;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use mrx_core::Document;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::connections::ConnectionsJson;
use super::known_hosts::KnownHostsJson;
use super::secrets::{SecretsIn, SecretsOut};
use super::session::SessionJson;
use super::{DataFile, Versioned, check_version, from_json, known, place, to_json};
use crate::error::{FileError, Place};

/// Names of files and SHA-256 of what is in them.
pub type Sums = BTreeMap<String, [u8; 32]>;

/// Every part keeps the version of its own file.
#[derive(Serialize)]
struct VaultOut<'a> {
    version: u32,
    connections: ConnectionsJson,
    known_hosts: KnownHostsJson,
    session: SessionJson,
    secrets: SecretsOut<'a>,
    /// The sums are base64.
    open_files: BTreeMap<&'a str, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VaultIn<'a> {
    #[allow(dead_code)] // Checked before.
    version: u32,
    connections: ConnectionsJson,
    known_hosts: KnownHostsJson,
    session: SessionJson,
    #[serde(borrow)]
    secrets: SecretsIn<'a>,
    open_files: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct Versions {
    connections: Versioned,
    known_hosts: Versioned,
    session: Versioned,
    secrets: Versioned,
}

/// `open_files`: the files that this vault replaces, see `leftovers.rs`.
pub fn vault_to_json(document: &Document, open_files: &Sums) -> io::Result<Zeroizing<Vec<u8>>> {
    let sums = open_files.iter();
    to_json(&VaultOut {
        version: DataFile::Vault.version(),
        connections: (&document.tree).into(),
        known_hosts: document.known_hosts.as_slice().into(),
        session: (&document.session).into(),
        secrets: (&document.secrets).into(),
        open_files: sums
            .map(|(name, sum)| (name.as_str(), STANDARD.encode(sum)))
            .collect(),
    })
}

pub fn vault_from_json(json: &[u8]) -> Result<(Document, Sums), FileError> {
    check_versions(json)?;
    let file: VaultIn<'_> = from_json(json, DataFile::Vault.version())?;
    let sum = |text: String| STANDARD.decode(text).ok()?.try_into().ok();
    let sums = file.open_files.into_iter();
    let sums: Option<Sums> = sums.map(|(name, text)| Some((name, sum(text)?))).collect();
    let document = Document {
        tree: file.connections.try_into()?,
        secrets: file.secrets.try_into()?,
        known_hosts: file.known_hosts.into(),
        session: file.session.into(),
    };
    Ok((document, sums.ok_or(FileError::Damaged(Place::OpenFiles))?))
}

/// The number for the copy of a vault that was read, if a part of it has an older version. Each
/// update that changed a part counts one more, so a copy does not take the name of an earlier one:
/// in 1 the connections and the session had version 1, in 2 only the session, and in 3 the session
/// had version 2.
pub(crate) fn older_vault(json: &[u8]) -> Option<u32> {
    let parts: Versions = serde_json::from_slice(json).ok()?;
    match (parts.connections.version, parts.session.version) {
        (1, _) => Some(1),
        (_, 1) => Some(2),
        (_, 2) => Some(3),
        _ => None,
    }
}

/// A part from a newer program must not look like a damaged one.
fn check_versions(json: &[u8]) -> Result<(), FileError> {
    check_version(json, DataFile::Vault.version())?;
    let parts: Versions = serde_json::from_slice(json).map_err(place)?;
    let read = [
        (DataFile::Connections, parts.connections),
        (DataFile::KnownHosts, parts.known_hosts),
        (DataFile::Session, parts.session),
        (DataFile::Secrets, parts.secrets),
    ]
    .map(|(file, part)| known(part.version, file.version()));
    let newer = |read: &&Result<u32, FileError>| matches!(read, Err(FileError::Newer { .. }));
    let first = read.iter().find(newer);
    first
        .or_else(|| read.iter().find(|read| read.is_err()))
        .map_or(Ok(()), |error| error.map(|_| ()))
}
