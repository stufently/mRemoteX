//! `known_hosts.json`, in the format of the prototype. `mrx-ssh` checks the keys.

use std::io;

use mrx_core::HostRecord;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::{VERSION, from_json, to_json};
use crate::error::FileError;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct KnownHostsJson {
    version: u32,
    hosts: Vec<HostJson>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HostJson {
    host: String,
    port: u16,
    /// As OpenSSH writes it: "ssh-ed25519 AAAA...".
    key: String,
}

pub fn known_hosts_to_json(records: &[HostRecord]) -> io::Result<Zeroizing<Vec<u8>>> {
    let hosts = records.iter().map(|record| HostJson {
        host: record.host.clone(),
        port: record.port,
        key: record.key.clone(),
    });
    to_json(&KnownHostsJson {
        version: VERSION,
        hosts: hosts.collect(),
    })
}

pub fn known_hosts_from_json(json: &[u8]) -> Result<Vec<HostRecord>, FileError> {
    let file: KnownHostsJson = from_json(json)?;
    let records = file.hosts.into_iter().map(|host| HostRecord {
        host: host.host,
        port: host.port,
        key: host.key,
    });
    Ok(records.collect())
}
