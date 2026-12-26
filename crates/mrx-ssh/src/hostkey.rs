//! Known host keys: which key each server had when the user agreed to it.

mod records;
mod turn;

use std::collections::BTreeMap;
use std::net::Ipv6Addr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use mrx_core::HostRecord;
use records::without_comment;
use russh::keys::{HashAlg, PublicKey};
use tokio::sync::Semaphore;

/// Server address in one spelling: lower case, IPv6 without brackets and in its
/// short form.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct HostId {
    host: String,
    port: u16,
}

impl HostId {
    pub fn new(host: &str, port: u16) -> Self {
        let bare = host.trim_start_matches('[').trim_end_matches(']');
        let host = match bare.parse::<Ipv6Addr>() {
            Ok(address) => address.to_string(),
            Err(_) => bare.to_lowercase(),
        };
        Self { host, port }
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn port(&self) -> u16 {
        self.port
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum HostKeyStatus {
    Trusted,
    Unknown,
    Changed { old_fingerprint: String },
}

#[derive(Debug, thiserror::Error)]
pub enum HostKeyError {
    #[error("the list of trusted keys is damaged: {0}")]
    Damaged(String),
    /// The text says why.
    #[error("{0}")]
    NotSaved(String),
    #[error("the host has another trusted key: {old_fingerprint}")]
    Changed { old_fingerprint: String },
    /// The key was not refused since the program has started, or the server has shown
    /// another one after it.
    #[error("this is not the last key that the server has shown")]
    NotShown,
    #[error("another program has changed the trusted keys, start this program again")]
    Conflict,
    #[error("this host key cannot be stored")]
    UnsupportedKey,
    #[error("the disk did not answer in time, it may still save the key later")]
    NoAnswer,
    #[error("internal error")]
    Internal,
}

/// Where the trusted keys are kept.
pub trait KnownHostsFile: Send + Sync + 'static {
    /// Saves the whole list. Can wait for the disk, so not for the thread of the window.
    /// After an error the new keys are not used, whatever is on the disk.
    fn save(&self, records: &[HostRecord]) -> Result<(), SaveKeysError>;
}

#[derive(Debug, thiserror::Error)]
pub enum SaveKeysError {
    /// Nothing was written: a key that somebody has removed must not come back.
    #[error("another program has changed the file")]
    ChangedOutside,
    #[error("{0}")]
    Failed(String),
}

/// One key for each host. The keys have no comments, so equal keys compare equal.
type KnownHosts = BTreeMap<HostId, PublicKey>;

struct Keys {
    /// What was saved.
    trusted: KnownHosts,
    /// The last key of each host, if it did not match the trusted one. For `replace`.
    refused: KnownHosts,
}

/// Trusted host keys. One store serves all tabs, and nobody else writes the list.
pub struct HostKeyStore {
    /// Nobody holds this while the disk works: it may hang.
    keys: Mutex<Keys>,
    file: Arc<dyn KnownHostsFile>,
    /// Held from the look at the list until the changed list is saved and in use. Two
    /// changes at once would write each other's old list.
    changing: Mutex<()>,
    /// One permit. See `in_turn`.
    saving: Arc<Semaphore>,
}

impl HostKeyStore {
    /// One bad record refuses the whole list: without it a changed key would look like
    /// a new host.
    pub fn new(
        records: Vec<HostRecord>,
        file: Arc<dyn KnownHostsFile>,
    ) -> Result<Self, HostKeyError> {
        let keys = Keys {
            trusted: records::read(&records)?,
            refused: KnownHosts::new(),
        };
        Ok(Self {
            keys: Mutex::new(keys),
            file,
            changing: Mutex::new(()),
            saving: Arc::new(Semaphore::new(1)),
        })
    }

    /// Never waits for the disk. A key that does not match is kept in memory for `replace`.
    pub fn check(&self, host: &HostId, key: &PublicKey) -> HostKeyStatus {
        let mut keys = lock(&self.keys);
        match keys.trusted.get(host) {
            None => HostKeyStatus::Unknown,
            Some(old) if old.key_data() == key.key_data() => {
                keys.refused.remove(host);
                HostKeyStatus::Trusted
            }
            Some(old) => {
                let old_fingerprint = fingerprint(old);
                keys.refused.insert(host.clone(), without_comment(key));
                HostKeyStatus::Changed { old_fingerprint }
            }
        }
    }

    /// Remembers the key and saves the list. Refuses if the host already has another key.
    /// The key is trusted only after it is saved. Can wait for the disk.
    pub fn trust(&self, host: &HostId, key: &PublicKey) -> Result<(), HostKeyError> {
        let _changing = lock(&self.changing);
        match self.check(host, key) {
            HostKeyStatus::Trusted => Ok(()),
            HostKeyStatus::Changed { old_fingerprint } => {
                Err(HostKeyError::Changed { old_fingerprint })
            }
            HostKeyStatus::Unknown => self.save(host, without_comment(key)),
        }
    }

    /// Replaces the key only if both fingerprints are what the user has seen: `old` is the
    /// trusted key, and `new` the last one that the server has shown instead. Can wait for
    /// the disk.
    pub fn replace(&self, host: &HostId, old: &str, new: &str) -> Result<(), HostKeyError> {
        let _changing = lock(&self.changing);
        let key = {
            let keys = lock(&self.keys);
            let trusted = keys.trusted.get(host).ok_or(HostKeyError::NotShown)?;
            let old_fingerprint = fingerprint(trusted);
            if old_fingerprint != old {
                return Err(HostKeyError::Changed { old_fingerprint });
            }
            let shown = keys.refused.get(host).filter(|key| fingerprint(key) == new);
            shown.ok_or(HostKeyError::NotShown)?.clone()
        };
        self.save(host, key)
    }

    /// Only for a caller that holds `changing`.
    fn save(&self, host: &HostId, key: PublicKey) -> Result<(), HostKeyError> {
        let mut updated = lock(&self.keys).trusted.clone();
        updated.insert(host.clone(), key);
        let saved = self.file.save(&records::write(&updated)?);
        saved.map_err(|error| match error {
            SaveKeysError::ChangedOutside => HostKeyError::Conflict,
            SaveKeysError::Failed(reason) => HostKeyError::NotSaved(reason),
        })?;
        lock(&self.keys).trusted = updated;
        Ok(())
    }
}

/// What the locks protect is replaced in one step, so it is valid after a panic too.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Fingerprint as "ssh-keygen -l" prints it: "SHA256:...".
pub fn fingerprint(key: &PublicKey) -> String {
    key.fingerprint(HashAlg::Sha256).to_string()
}
