//! Opening the folder.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use mrx_core::{Document, Secrets};

use super::load::{Loaded, SecretsFile, load, load_vault, read_secrets};
use super::recovery::Seen;
use super::used::{missing_secrets, used};
use super::{
    Folder, LockedStore, OpenError, Opened, Problem, Recovery, SecretsKey, Store, Warning,
    add_leftovers,
};
use crate::disk::{Disk, RealDisk, finish};
use crate::files::{DataFile, connections_from_json, known_hosts_from_json, session_from_json};
use crate::lock::{FolderLock, LockError};
use crate::protect::KeyProtector;

/// Creates the folder if it is not there. No other program can open it until all that
/// this returns is gone.
pub fn open(dir: &Path, protector: Arc<dyn KeyProtector>) -> Result<Opened, OpenError> {
    fs::create_dir_all(dir).map_err(OpenError::Folder)?;
    let lock = FolderLock::take(dir).map_err(|error| match error {
        LockError::InUse { pid } => OpenError::InUse { pid },
        LockError::Io(error) => OpenError::Folder(error),
    })?;
    let folder = Folder {
        disk: Box::new(RealDisk::new(dir)),
        protector,
        _lock: Some(lock),
    };
    open_folder(folder, Vec::new())
}

/// Opens a disk that nobody else uses, without a lock. For tests.
pub fn open_on(disk: Box<dyn Disk>, protector: Arc<dyn KeyProtector>) -> Result<Opened, OpenError> {
    let folder = Folder {
        disk,
        protector,
        _lock: None,
    };
    open_folder(folder, Vec::new())
}

/// Reads everything first. If something is wrong, the folder stays as it is.
pub(super) fn open_folder(folder: Folder, warnings: Vec<Warning>) -> Result<Opened, OpenError> {
    open_again(folder, warnings, false)
}

/// The same for a folder that had a vault. It stays `Locked` whatever happened to the files:
/// the open ones can be old, and nobody has given the password.
pub(crate) fn open_locked(folder: Folder, warnings: Vec<Warning>) -> Result<Opened, OpenError> {
    open_again(folder, warnings, true)
}

fn open_again(
    mut folder: Folder,
    mut warnings: Vec<Warning>,
    had_vault: bool,
) -> Result<Opened, OpenError> {
    let seen = Seen::all(folder.disk.as_ref(), DataFile::Vault);
    match load_vault(folder.disk.as_ref())? {
        Loaded::Absent if had_vault => {
            let problem = Problem::Damaged {
                file: DataFile::Vault,
                previous_copy: false,
            };
            let locked = LockedStore::damaged(folder, warnings, problem, seen);
            return Ok(Opened::Locked(Box::new(locked)));
        }
        Loaded::Absent => {}
        Loaded::Good(..) => {
            clean_up(&mut folder, DataFile::Vault, &mut warnings)?;
            let locked = LockedStore::new(folder, warnings);
            return Ok(Opened::Locked(Box::new(locked)));
        }
        Loaded::Bad(problem) => {
            let locked = LockedStore::damaged(folder, warnings, problem, seen);
            return Ok(Opened::Locked(Box::new(locked)));
        }
    }
    let read = match read_files(&folder)? {
        Ok(read) => read,
        Err(problem) => return Recovery::ask(folder, problem, warnings),
    };
    for file in [
        DataFile::Vault,
        DataFile::Connections,
        DataFile::Secrets,
        DataFile::KnownHosts,
        DataFile::Session,
    ] {
        clean_up(&mut folder, file, &mut warnings)?;
    }

    let Read {
        written,
        files,
        secrets_key,
    } = read;
    if matches!(secrets_key, SecretsKey::Unreadable) {
        warnings.push(Warning::SecretsUnreadable);
    } else {
        warnings.extend(missing_secrets(&written));
    }
    let mut document = written.clone();
    document.secrets = used(&written.tree, &written.secrets);
    let store = Store {
        folder,
        written,
        files,
        attempts: BTreeMap::new(),
        secrets_key,
        vault: None,
        restart_needed: false,
    };
    Ok(Opened::Ready(Box::new(store), document, warnings))
}

pub(super) struct Read {
    written: Document,
    files: BTreeMap<DataFile, Vec<u8>>,
    secrets_key: SecretsKey,
}

/// A newer file comes before every problem: then nothing may be written at all.
pub(super) fn read_files(folder: &Folder) -> Result<Result<Read, Problem>, OpenError> {
    let disk = folder.disk.as_ref();
    let tree = load(disk, DataFile::Connections, connections_from_json)?;
    let secrets = |bytes: &[u8]| read_secrets(folder.protector.as_ref(), bytes);
    let secrets = load(disk, DataFile::Secrets, secrets)?;
    let known_hosts = load(disk, DataFile::KnownHosts, known_hosts_from_json)?;
    let session = load(disk, DataFile::Session, session_from_json)?;

    let collect = || {
        let mut files = BTreeMap::new();
        let mut written = Document {
            tree: take(tree, DataFile::Connections, &mut files)?.unwrap_or_default(),
            secrets: Secrets::default(),
            known_hosts: take(known_hosts, DataFile::KnownHosts, &mut files)?.unwrap_or_default(),
            session: take(session, DataFile::Session, &mut files)?.unwrap_or_default(),
        };
        let secrets_key = match take(secrets, DataFile::Secrets, &mut files)? {
            None => SecretsKey::None,
            Some(SecretsFile::Unreadable) => SecretsKey::Unreadable,
            Some(SecretsFile::Open(slot, key, secrets)) => {
                written.secrets = secrets;
                SecretsKey::Open(slot, key)
            }
        };
        Ok(Read {
            written,
            files,
            secrets_key,
        })
    };
    Ok(collect())
}

fn take<T>(
    loaded: Loaded<T>,
    file: DataFile,
    files: &mut BTreeMap<DataFile, Vec<u8>>,
) -> Result<Option<T>, Problem> {
    match loaded {
        Loaded::Absent => Ok(None),
        Loaded::Bad(problem) => Err(problem),
        Loaded::Good(value, bytes) => {
            files.insert(file, bytes);
            Ok(Some(value))
        }
    }
}

/// Ends or removes what an interrupted save has left.
pub(crate) fn clean_up(
    folder: &mut Folder,
    file: DataFile,
    warnings: &mut Vec<Warning>,
) -> Result<(), OpenError> {
    let left = finish(folder.disk.as_mut(), file).map_err(|error| OpenError::Io(file, error))?;
    add_leftovers(warnings, left);
    Ok(())
}
