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
use super::{VERSION, Versioned, from_json, known, place, to_json};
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
        version: VERSION,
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
    let file: VaultIn<'_> = from_json(json)?;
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

/// A part from a newer program must not look like a damaged one.
fn check_versions(json: &[u8]) -> Result<(), FileError> {
    super::check_version(json)?;
    let parts: Versions = serde_json::from_slice(json).map_err(place)?;
    let versions = [
        parts.connections.version,
        parts.known_hosts.version,
        parts.session.version,
        parts.secrets.version,
    ];
    let newest = versions.into_iter().max().unwrap_or(VERSION);
    known(newest)?;
    versions.into_iter().try_for_each(known)
}
