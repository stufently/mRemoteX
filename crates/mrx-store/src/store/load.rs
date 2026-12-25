//! Reads the files and changes nothing.

use std::io;

use mrx_core::Secrets;

use super::{OpenError, Problem};
use crate::container::{Content, DataKey, KeySlot, Sealed, read_header};
use crate::disk::{Disk, copy_name, new_name};
use crate::error::{FileError, Place};
use crate::files::{DataFile, secrets_from_json};
use crate::protect::KeyProtector;

pub(crate) enum Loaded<T> {
    /// Neither the file nor a previous copy.
    Absent,
    /// With its bytes.
    Good(T, Vec<u8>),
    Bad(Problem),
}

pub(super) enum SecretsFile {
    Open(KeySlot, DataKey, Secrets),
    /// The file is whole, but this account does not get the key.
    Unreadable,
}

type Bytes = Result<Vec<u8>, FileError>;

/// The file as `finish` would leave it. An error for a newer version, also of the previous
/// copy if that is needed.
pub(super) fn load<T>(
    disk: &dyn Disk,
    file: DataFile,
    parse: impl Fn(&[u8]) -> Result<T, FileError>,
) -> Result<Loaded<T>, OpenError> {
    let failed = |error| OpenError::Io(file, error);
    let parse = |bytes: Bytes| {
        let bytes = bytes?;
        Ok((parse(&bytes)?, bytes))
    };
    let missing = match current(disk, file).map_err(failed)?.map(parse) {
        Some(Ok((value, bytes))) => return Ok(Loaded::Good(value, bytes)),
        Some(Err(FileError::Newer { version })) => return Err(OpenError::Newer { file, version }),
        Some(Err(FileError::Damaged(_))) => false,
        None => true,
    };
    let copy = has_copy(disk, file, parse)?;
    Ok(match (missing, copy) {
        (true, None) => Loaded::Absent,
        (true, Some(true)) => Loaded::Bad(Problem::Missing { file }),
        (_, copy) => Loaded::Bad(Problem::Damaged {
            file,
            previous_copy: copy.unwrap_or(false),
        }),
    })
}

/// None: there is no previous copy. Some(false): it is damaged.
fn has_copy<T>(
    disk: &dyn Disk,
    file: DataFile,
    parse: impl Fn(Bytes) -> Result<T, FileError>,
) -> Result<Option<bool>, OpenError> {
    let copy = read(disk, &copy_name(file.name())).map_err(|error| OpenError::Io(file, error))?;
    match copy.map(parse) {
        Some(Err(FileError::Newer { version })) => Err(OpenError::Newer { file, version }),
        copy => Ok(copy.map(|copy| copy.is_ok())),
    }
}

/// A whole `.new` is the file if there is no other. A link never is.
fn current(disk: &dyn Disk, file: DataFile) -> io::Result<Option<Bytes>> {
    let found = read(disk, file.name())?;
    let new = new_name(file.name());
    if found.is_some() || disk.is_link(&new)? {
        return Ok(found);
    }
    let whole = |bytes: &Bytes| bytes.as_ref().is_ok_and(|bytes| file.is_whole(bytes));
    Ok(read(disk, &new)?.filter(whole))
}

/// A file that is too long is damaged.
fn read(disk: &dyn Disk, name: &str) -> io::Result<Option<Bytes>> {
    match disk.read(name) {
        Err(error) if error.kind() == io::ErrorKind::FileTooLarge => {
            Ok(Some(Err(FileError::Damaged(Place::Size))))
        }
        found => Ok(found?.map(Ok)),
    }
}

/// All that can be checked without the password.
pub(crate) fn load_vault(disk: &dyn Disk) -> Result<Loaded<()>, OpenError> {
    load(disk, DataFile::Vault, check_vault)
}

/// Whether `vault.mrx.bak` can be used, as far as this shows without the password.
pub(crate) fn vault_has_copy(disk: &dyn Disk) -> Result<bool, OpenError> {
    let copy = has_copy(disk, DataFile::Vault, |bytes| check_vault(&bytes?))?;
    Ok(copy.unwrap_or(false))
}

fn check_vault(bytes: &[u8]) -> Result<(), FileError> {
    read_vault(bytes).map(|_| ())
}

/// Only a master password opens a vault. One with a key from Windows is not ours.
pub(crate) fn read_vault(bytes: &[u8]) -> Result<Sealed<'_>, FileError> {
    let sealed = read_header(bytes)?.expect(Content::Vault)?;
    match sealed.slot() {
        KeySlot::Argon2id { .. } => Ok(sealed),
        KeySlot::Dpapi { .. } => Err(FileError::Damaged(Place::Header)),
    }
}

pub(super) fn read_secrets(
    protector: &dyn KeyProtector,
    bytes: &[u8],
) -> Result<SecretsFile, FileError> {
    let sealed = read_header(bytes)?.expect(Content::Secrets)?;
    let KeySlot::Dpapi { blob } = sealed.slot() else {
        return Err(FileError::Damaged(Place::Header));
    };
    // The sum was right, so the file is as it was written. If the key is refused or does
    // not fit, this is another account.
    let key = protector.unprotect(blob).ok();
    let Some(key) = key.and_then(|key| DataKey::from_bytes(&key)) else {
        return Ok(SecretsFile::Unreadable);
    };
    let Ok(plain) = sealed.open(&key) else {
        return Ok(SecretsFile::Unreadable);
    };
    let secrets = secrets_from_json(&plain)?;
    Ok(SecretsFile::Open(sealed.slot().clone(), key, secrets))
}
