//! Known host keys: which key each server had when the user agreed to it.

use std::collections::BTreeMap;
use std::fs::{self, File, TryLockError};
use std::io::{self, Write};
use std::net::Ipv6Addr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use russh::keys::{HashAlg, PublicKey};
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;
use tokio::sync::Semaphore;

const FORMAT_VERSION: u32 = 1;

/// How long to wait for others who save a key. Each of them only reads and writes
/// one small file.
const LOCK_WAIT: Duration = Duration::from_secs(5);
const LOCK_RETRY: Duration = Duration::from_millis(20);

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
    #[error("cannot read the host key file")]
    Read(#[source] io::Error),
    #[error("the host key file is damaged: {0}")]
    Damaged(String),
    #[error("cannot save the host key file")]
    Write(#[source] io::Error),
    #[error("the host has another trusted key: {old_fingerprint}")]
    Changed { old_fingerprint: String },
    /// Some host, not always the one being trusted, has one key in memory and
    /// another in the file.
    #[error("the host key file was changed and contradicts the keys in use")]
    Conflict,
    #[error("another running copy of the program keeps the host key file locked")]
    Busy,
    #[error("this host key cannot be stored")]
    UnsupportedKey,
}

/// One key for each host. The keys have no comments, so equal keys compare equal.
type KnownHosts = BTreeMap<HostId, PublicKey>;

/// Trusted host keys in a JSON file. One store serves all tabs.
#[derive(Debug)]
pub struct HostKeyStore {
    path: PathBuf,
    /// The saved keys. Nobody holds this while the disk works: it may hang.
    known: Mutex<KnownHosts>,
    /// One permit. Sessions take it before they give a save to a thread, so a dead
    /// disk holds one thread and not one for each tab.
    pub(crate) saving: Arc<Semaphore>,
}

impl HostKeyStore {
    /// A missing file is an empty store. A file that cannot be read or understood
    /// is an error: otherwise a changed key would look like a new host.
    pub fn open(path: PathBuf) -> Result<Self, HostKeyError> {
        let known = Mutex::new(load(&path)?);
        let saving = Arc::new(Semaphore::new(1));
        Ok(Self {
            path,
            known,
            saving,
        })
    }

    /// Never waits for the disk.
    pub fn check(&self, host: &HostId, key: &PublicKey) -> HostKeyStatus {
        status(&self.lock(), host, key)
    }

    /// Remembers the key and saves the file. Refuses if the host already has
    /// another key. The key is trusted only after it is saved.
    pub fn trust(&self, host: &HostId, key: &PublicKey) -> Result<(), HostKeyError> {
        // Held until the end, so that neither two running copies of the program nor
        // two tabs can both add a key. Only its holder changes the known keys.
        let _file_lock = lock_file(&self.path)?;
        refuse_changed(&self.lock(), host, key)?;
        // Another running copy of the program may have saved keys since.
        let saved = load(&self.path)?;
        let mut updated = {
            let mut known = self.lock();
            if saved
                .iter()
                .any(|(host, key)| known.get(host).is_some_and(|old| old != key))
            {
                return Err(HostKeyError::Conflict);
            }
            known.extend(saved);
            refuse_changed(&known, host, key)?;
            known.clone()
        };
        updated.insert(host.clone(), without_comment(key));
        save(&self.path, &updated)?;
        *self.lock() = updated;
        Ok(())
    }

    fn lock(&self) -> MutexGuard<'_, KnownHosts> {
        // The map only ever holds saved entries, so it is valid after a panic too.
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Fingerprint as "ssh-keygen -l" prints it: "SHA256:...".
pub fn fingerprint(key: &PublicKey) -> String {
    key.fingerprint(HashAlg::Sha256).to_string()
}

fn status(known: &KnownHosts, host: &HostId, key: &PublicKey) -> HostKeyStatus {
    match known.get(host) {
        None => HostKeyStatus::Unknown,
        Some(old) if old.key_data() == key.key_data() => HostKeyStatus::Trusted,
        Some(old) => HostKeyStatus::Changed {
            old_fingerprint: fingerprint(old),
        },
    }
}

fn refuse_changed(known: &KnownHosts, host: &HostId, key: &PublicKey) -> Result<(), HostKeyError> {
    match status(known, host, key) {
        HostKeyStatus::Changed { old_fingerprint } => {
            Err(HostKeyError::Changed { old_fingerprint })
        }
        HostKeyStatus::Trusted | HostKeyStatus::Unknown => Ok(()),
    }
}

fn without_comment(key: &PublicKey) -> PublicKey {
    PublicKey::from(key.key_data().clone())
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoreFile {
    version: u32,
    hosts: Vec<StoredHost>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredHost {
    host: String,
    port: u16,
    /// OpenSSH text form: "ssh-ed25519 AAAA...".
    key: String,
}

fn load(path: &Path) -> Result<KnownHosts, HostKeyError> {
    match fs::read(path) {
        Ok(json) => parse(&json),
        // A link that leads nowhere is also "not found", but the store exists.
        Err(error) if error.kind() == io::ErrorKind::NotFound && !path.is_symlink() => {
            Ok(KnownHosts::new())
        }
        Err(error) => Err(HostKeyError::Read(error)),
    }
}

fn parse(json: &[u8]) -> Result<KnownHosts, HostKeyError> {
    let file: StoreFile =
        serde_json::from_slice(json).map_err(|error| HostKeyError::Damaged(error.to_string()))?;
    if file.version != FORMAT_VERSION {
        return Err(HostKeyError::Damaged(format!(
            "unknown version {}",
            file.version
        )));
    }
    let mut known = KnownHosts::new();
    for entry in file.hosts {
        let key = PublicKey::from_openssh(&entry.key)
            .map_err(|error| HostKeyError::Damaged(format!("bad key: {error}")))?;
        let host = HostId::new(&entry.host, entry.port);
        if known.insert(host, without_comment(&key)).is_some() {
            return Err(HostKeyError::Damaged("a host is listed twice".to_owned()));
        }
    }
    Ok(known)
}

fn to_json(known: &KnownHosts) -> Result<Vec<u8>, HostKeyError> {
    let mut hosts = Vec::with_capacity(known.len());
    for (id, key) in known {
        hosts.push(StoredHost {
            host: id.host.clone(),
            port: id.port,
            key: key.to_openssh().map_err(|_| HostKeyError::UnsupportedKey)?,
        });
    }
    let file = StoreFile {
        version: FORMAT_VERSION,
        hosts,
    };
    let json =
        serde_json::to_vec_pretty(&file).map_err(|error| HostKeyError::Write(error.into()))?;
    // A server chooses its key. One that does not read back would make the whole
    // file damaged at the next start.
    match parse(&json) {
        Ok(read_back) if read_back == *known => Ok(json),
        _ => Err(HostKeyError::UnsupportedKey),
    }
}

/// Takes the lock between all running copies of the program. It ends with the
/// returned file, also when the program crashes. The lock file is never removed:
/// somebody may be waiting for it, while the next one would lock a new file.
fn lock_file(store: &Path) -> Result<File, HostKeyError> {
    fs::create_dir_all(directory(store)).map_err(HostKeyError::Write)?;
    // The store itself is replaced by every save, so it cannot be the lock.
    let mut path = store.as_os_str().to_owned();
    path.push(".lock");
    let file = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(HostKeyError::Write)?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::Error(error)) => return Err(HostKeyError::Write(error)),
            Err(TryLockError::WouldBlock) if start.elapsed() >= LOCK_WAIT => {
                return Err(HostKeyError::Busy);
            }
            Err(TryLockError::WouldBlock) => thread::sleep(LOCK_RETRY),
        }
    }
}

fn directory(store: &Path) -> &Path {
    match store.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    }
}

/// Replaces the file in one step: after a failure or a crash the old file is
/// still there, complete.
fn save(path: &Path, known: &KnownHosts) -> Result<(), HostKeyError> {
    let json = to_json(known)?;
    replace_file(path, &json).map_err(HostKeyError::Write)
}

fn replace_file(path: &Path, content: &[u8]) -> io::Result<()> {
    // In the same directory: a rename works only within one file system.
    let mut file = NamedTempFile::new_in(directory(path))?;
    file.write_all(content)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}
