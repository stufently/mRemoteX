//! The previous copy of the vault, when it has another password.

use crate::disk::{Disk, copy_name, new_name};
use crate::error::FileError;
use crate::files::DataFile;
use crate::store::{Warning, read_vault};

/// After the vault was opened: whether its copy has another key. Then it is from before a
/// change that was interrupted, and its password must not open anything. A damaged one is
/// of no use next to a good vault.
pub(super) fn has_other_copy(disk: &dyn Disk, vault: &[u8]) -> bool {
    match disk.read(&copy_name(DataFile::Vault.name())) {
        Ok(Some(copy)) => has_other_key(&copy, vault).unwrap_or(true),
        // Too long is no vault of ours. If it is not readable now, the next unlock looks.
        Ok(None) | Err(_) => false,
    }
}

/// None: it is damaged.
fn has_other_key(copy: &[u8], vault: &[u8]) -> Option<bool> {
    match (read_vault(copy), read_vault(vault)) {
        (Ok(copy), Ok(vault)) => Some(copy.slot() != vault.slot()),
        (Err(FileError::Damaged(_)), _) => None,
        // Nobody can tell for a newer version.
        (Err(FileError::Newer { .. }), _) | (_, Err(_)) => Some(false),
    }
}

/// Makes the copy the same as the vault. If that is impossible, no copy is better than one
/// with the former password.
pub(super) fn renew_copy(disk: &mut dyn Disk, vault: &[u8], warnings: &mut Vec<Warning>) {
    let copy = copy_name(DataFile::Vault.name());
    if matches!(disk.is_link(&copy), Ok(true)) {
        warnings.push(Warning::LinkRemoved(copy.clone()));
    }
    let written = disk.write_new(&copy, vault);
    if written.is_ok() {
        let _ = disk.rename(&new_name(&copy), &copy);
        let _ = disk.sync_dir();
    }
    // An error can come after the rename has worked.
    if matches!(disk.read(&copy), Ok(Some(now)) if now == vault) {
        return;
    }
    for name in [new_name(&copy), copy] {
        // From before: after an error the file can be empty, and a power loss brings it back.
        let is_old = match disk.read(&name) {
            Ok(None) => false,
            Ok(Some(left)) => has_other_key(&left, vault).unwrap_or_default(),
            Err(_) => true,
        };
        if disk.erase(&name).is_err() && is_old {
            warnings.push(Warning::OldPasswordLeft(name));
        }
    }
    let _ = disk.sync_dir();
}
