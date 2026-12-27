//! The list of keys as it is saved.

use mrx_core::HostRecord;
use russh::keys::PublicKey;

use super::{HostId, HostKeyError, KnownHosts};
use crate::error::printable;

/// All records or none. The texts name the host, which can come from a file that somebody
/// has edited.
pub(super) fn read(records: &[HostRecord]) -> Result<KnownHosts, HostKeyError> {
    let mut known = KnownHosts::new();
    for record in records {
        let damaged = |what: &str| {
            let host = printable(&record.host);
            HostKeyError::Damaged(format!("{what} {host}, port {}", record.port))
        };
        let key = PublicKey::from_openssh(&record.key);
        let key = key.map_err(|_| damaged("it has no valid key for"))?;
        let host = HostId::new(&record.host, record.port);
        if known.insert(host, without_comment(&key)).is_some() {
            return Err(damaged("it has more than one key for"));
        }
    }
    Ok(known)
}

pub(super) fn write(known: &KnownHosts) -> Result<Vec<HostRecord>, HostKeyError> {
    let record = |(id, key): (&HostId, &PublicKey)| {
        let key = key.to_openssh().map_err(|_| HostKeyError::UnsupportedKey)?;
        Ok(HostRecord {
            host: id.host().to_owned(),
            port: id.port(),
            key,
        })
    };
    let records: Vec<_> = known.iter().map(record).collect::<Result<_, _>>()?;
    // A server chooses its key. One that does not read back would make the whole list
    // damaged at the next start.
    match read(&records) {
        Ok(read_back) if read_back == *known => Ok(records),
        _ => Err(HostKeyError::UnsupportedKey),
    }
}

pub(super) fn without_comment(key: &PublicKey) -> PublicKey {
    PublicKey::from(key.key_data().clone())
}
