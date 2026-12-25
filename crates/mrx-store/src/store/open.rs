//! Opening the folder.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;

use mrx_core::{Document, NodeId, Props, SecretId, SecretKind, SecretSource, Secrets, Tree};

use super::load::{Loaded, SecretsFile, load, load_vault, read_secrets};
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
pub(super) fn open_folder(
    mut folder: Folder,
    mut warnings: Vec<Warning>,
) -> Result<Opened, OpenError> {
    match load_vault(folder.disk.as_ref())? {
        Loaded::Absent => {}
        vault => {
            if matches!(vault, Loaded::Good(..)) {
                clean_up(&mut folder, DataFile::Vault, &mut warnings)?;
            }
            return Ok(Opened::Locked(Box::new(LockedStore { folder, warnings })));
        }
    }
    let read = match read_files(&folder)? {
        Ok(read) => read,
        Err(problem) => {
            let recovery = Recovery::new(folder, problem, warnings);
            return Ok(Opened::Problem(Box::new(recovery)));
        }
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
    let saved = saved_secrets(&written.tree);
    if matches!(secrets_key, SecretsKey::Unreadable) {
        warnings.push(Warning::SecretsUnreadable);
    } else {
        let missing = saved
            .iter()
            .filter(|(.., id)| written.secrets.get(*id).is_none());
        warnings.extend(missing.map(|&(node, kind, _)| Warning::SecretMissing(node, kind)));
    }
    let mut document = written.clone();
    document.secrets = only(
        &written.secrets,
        &saved.iter().map(|&(.., id)| id).collect(),
    );
    let store = Store {
        folder,
        written,
        files,
        attempts: BTreeMap::new(),
        secrets_key,
    };
    Ok(Opened::Ready(Box::new(store), document, warnings))
}

struct Read {
    written: Document,
    files: BTreeMap<DataFile, Vec<u8>>,
    secrets_key: SecretsKey,
}

/// A newer file comes before every problem: then nothing may be written at all.
fn read_files(folder: &Folder) -> Result<Result<Read, Problem>, OpenError> {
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
pub(super) fn clean_up(
    folder: &mut Folder,
    file: DataFile,
    warnings: &mut Vec<Warning>,
) -> Result<(), OpenError> {
    let left = finish(folder.disk.as_mut(), file).map_err(|error| OpenError::Io(file, error))?;
    add_leftovers(warnings, left);
    Ok(())
}

/// Every place in the tree that names a saved value.
pub(super) fn saved_secrets(tree: &Tree) -> Vec<(NodeId, SecretKind, SecretId)> {
    let mut found = Vec::new();
    let mut open = tree.children(None).to_vec();
    while let Some(id) = open.pop() {
        open.extend(tree.children(Some(id)));
        let Some(node) = tree.get(id) else { continue };
        let Props {
            password,
            passphrase,
            ..
        } = &node.own;
        for (kind, source) in [
            (SecretKind::Password, password),
            (SecretKind::Passphrase, passphrase),
        ] {
            if let Some(SecretSource::Saved(secret)) = source {
                found.push((id, kind, *secret));
            }
        }
    }
    found
}

pub(super) fn only(secrets: &Secrets, ids: &BTreeSet<SecretId>) -> Secrets {
    let used = secrets.iter().filter(|(id, _)| ids.contains(id));
    used.map(|(id, value)| (id, value.clone())).collect()
}
