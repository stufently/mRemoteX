//! The content of `secrets.mrx`: which passwords go into it, and its key.

use std::collections::BTreeSet;
use std::io;

use mrx_core::{Secrets, Tree};

use super::used::{only, saved_secrets};
use super::{Folder, SecretsKey, Store, StoreError};
use crate::container::{Content, DataKey, KeySlot, SealError, seal};
use crate::files::{DataFile, secrets_to_json};

impl Store {
    /// The new `secrets.mrx` and what is in it. None: it stays as it is.
    pub(super) fn seal_secrets(
        &mut self,
        tree: &Tree,
        secrets: &Secrets,
    ) -> Result<Option<(Vec<u8>, Secrets)>, StoreError> {
        let ids = |tree| saved_secrets(tree).into_iter().map(|(.., id)| id);
        let mut used: BTreeSet<_> = ids(tree).collect();
        let new = only(secrets, &used);
        if matches!(self.secrets_key, SecretsKey::Unreadable) {
            let nothing_new = new.iter().next().is_none();
            return nothing_new
                .then_some(None)
                .ok_or(StoreError::SecretsUnreadable);
        }
        // Until the new tree is there, the one on the disk needs its passwords, and then
        // the previous copy does.
        used.extend(ids(&self.written.tree));
        let old = only(&self.written.secrets, &used);
        let both = old.iter().chain(new.iter());
        let all: Secrets = both.map(|(id, value)| (id, value.clone())).collect();
        if all == self.written.secrets {
            return Ok(None);
        }

        let file = DataFile::Secrets;
        let failed = |error| seal_failed(file, error);
        let json = secrets_to_json(&all).map_err(|error| StoreError::Io(file, error))?;
        if !matches!(self.secrets_key, SecretsKey::Open(..)) {
            self.secrets_key = new_key(&self.folder)?;
        }
        let SecretsKey::Open(slot, key) = &self.secrets_key else {
            return Err(StoreError::SecretsUnreadable);
        };
        let sealed = seal(Content::Secrets, slot, key, &json).map_err(failed)?;
        Ok(Some((sealed, all)))
    }
}

pub(crate) fn seal_failed(file: DataFile, error: SealError) -> StoreError {
    match error {
        SealError::TooLarge => StoreError::TooLarge(file),
        error => StoreError::Io(file, io::Error::other(error)),
    }
}

/// Protected by the system, for a `secrets.mrx` that is not there yet.
pub(crate) fn new_key(folder: &Folder) -> Result<SecretsKey, StoreError> {
    let key = DataKey::random().map_err(|error| seal_failed(DataFile::Secrets, error))?;
    let blob = folder.protector.protect(key.expose());
    let blob = blob.map_err(StoreError::Protect)?;
    Ok(SecretsKey::Open(KeySlot::Dpapi { blob }, key))
}
