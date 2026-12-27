//! Opening the folder.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use super::aside::exists;
use super::load::{Loaded, load_vault};
use super::read::{Read, read_files};
use super::recovery::Seen;
use super::used::{missing_secrets, used};
use super::{
    Folder, LockedStore, OpenError, Opened, Problem, Recovery, SecretsKey, Store, Warning,
    add_leftovers,
};
use crate::disk::{Disk, RealDisk, finish};
use crate::files::DataFile;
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
    reopen(folder, warnings).map_err(|(_, error)| error)
}

/// The same for a folder that had a vault. It stays `Locked` whatever happened to the files:
/// the open ones can be old, and nobody has given the password.
pub(crate) fn open_locked(folder: Folder, warnings: Vec<Warning>) -> Result<Opened, OpenError> {
    open_again(folder, warnings, true).map_err(|(_, error)| error)
}

/// Gives the folder back with an error, so that it stays locked for this program. Only
/// after a person has decided that there is no vault any more.
pub(crate) fn reopen(
    folder: Folder,
    warnings: Vec<Warning>,
) -> Result<Opened, (Folder, OpenError)> {
    open_again(folder, warnings, false)
}

enum Found {
    Locked(Option<(Problem, [Seen; 3])>),
    Problem(Problem),
    Open(Box<Read>),
}

fn open_again(
    mut folder: Folder,
    mut warnings: Vec<Warning>,
    had_vault: bool,
) -> Result<Opened, (Folder, OpenError)> {
    let found = match look(&mut folder, &mut warnings, had_vault) {
        Ok(found) => found,
        Err(error) => return Err((folder, error)),
    };
    let Read {
        written,
        files,
        secrets_key,
        older,
    } = match found {
        Found::Locked(problem) => {
            let locked = LockedStore::new(folder, warnings, problem);
            return Ok(Opened::Locked(Box::new(locked)));
        }
        Found::Problem(problem) => return Recovery::ask(folder, problem, warnings),
        Found::Open(read) => *read,
    };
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
        older,
        restart_needed: false,
    };
    Ok(Opened::Ready(Box::new(store), document, warnings))
}

fn look(
    folder: &mut Folder,
    warnings: &mut Vec<Warning>,
    had_vault: bool,
) -> Result<Found, OpenError> {
    let vault = DataFile::Vault;
    let seen = Seen::all(folder.disk.as_ref(), vault);
    match load_vault(folder.disk.as_ref())? {
        Loaded::Absent if had_vault => {
            let problem = Problem::Damaged {
                file: vault,
                previous_copy: false,
            };
            return Ok(Found::Locked(Some((problem, seen))));
        }
        Loaded::Absent => {}
        Loaded::Good(..) => {
            // Next to a vault a whole `.new` can have the list of the open files, see
            // `master/turn_off.rs`. It stays until the password is right.
            let there = exists(folder.disk.as_ref(), vault.name());
            if !there.map_err(|error| OpenError::Io(vault, error))? {
                clean_up(folder, vault, warnings)?;
            }
            return Ok(Found::Locked(None));
        }
        Loaded::Bad(problem) => return Ok(Found::Locked(Some((problem, seen)))),
    }
    let read = match read_files(folder)? {
        Ok(read) => read,
        Err(problem) => return Ok(Found::Problem(problem)),
    };
    for file in [
        vault,
        DataFile::Connections,
        DataFile::Secrets,
        DataFile::KnownHosts,
        DataFile::Session,
    ] {
        clean_up(folder, file, warnings)?;
    }
    Ok(Found::Open(Box::new(read)))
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
