//! Another master password: a new salt and a new key of the content.

use secrecy::{ExposeSecret, SecretString};

use super::copy::renew_copy;
use super::vault::Vault;
use super::{MIN_CHARACTERS, MasterError, failed, no_master_password};
use crate::container::Kdf;
use crate::files::{DataFile, unfinished_versions};
use crate::leftovers::{any_left, extra_files, has_content, vault_remains};
use crate::store::{Store, Warning};

impl Store {
    /// Afterwards the old password opens nothing in the folder, except what
    /// `Warning::OldPasswordLeft` names.
    ///
    /// `delete`: the files of `ExtraFiles::older_password` that a person agreed to delete. If
    /// there are others: `FilesLeft`. After any error the old password counts. If it is
    /// `RestartNeeded`, the next start can ask for the new one.
    pub fn change_master_password(
        &mut self,
        old: &SecretString,
        new: &SecretString,
        delete: &[String],
    ) -> Result<Vec<Warning>, MasterError> {
        self.change_master_password_with(old, new, delete, Kdf::DEFAULT)
    }

    /// With other numbers for the key. For tests, which would take too long otherwise.
    pub fn change_master_password_with(
        &mut self,
        old: &SecretString,
        new: &SecretString,
        delete: &[String],
        kdf: Kdf,
    ) -> Result<Vec<Warning>, MasterError> {
        self.check(DataFile::Vault)?;
        let vault = self.vault.as_ref().ok_or_else(no_master_password)?;
        if new.expose_secret().chars().count() < MIN_CHARACTERS {
            return Err(MasterError::TooShort);
        }
        self.agreed(delete)?;
        vault.check(old)?;
        // Only for somebody who knows the old one.
        if new.expose_secret() == old.expose_secret() {
            return Err(MasterError::SamePassword);
        }

        let mut list = vault.open_files.clone();
        if !any_left(self.folder.disk.as_ref(), &list) {
            list.clear();
        }
        let vault = Vault::new(new, kdf, list)?;
        let document = self.written.clone();
        let bytes = vault.seal(&document)?;
        // The keys took a while. Nothing was written until here.
        self.check(DataFile::Vault)?;
        let agreed = self.agreed(delete)?;

        let mut warnings = Vec::new();
        // Nobody is asked about what a failed save has left, as with `vault.mrx.bak.new`.
        let disk = self.folder.disk.as_ref();
        let mut former = vault_remains(disk).map_err(failed)?;
        former.extend(agreed);
        self.erase_extra(former, &mut warnings)?;
        self.write_vault(&bytes, new, |read, sums| {
            *read == document && *sums == vault.open_files
        })?;
        self.put_vault_in_place(&bytes, &mut warnings)?;
        renew_copy(self.folder.disk.as_mut(), &bytes, &mut warnings);
        // Reading the vault back took a while, too. Nobody was asked about what came
        // meanwhile, so it is only named. No list is no error: the new password counts.
        let disk = self.folder.disk.as_ref();
        let late = extra_files(disk).map(|late| late.older_password);
        // The next start would give these the name of a copy.
        let unfinished = unfinished_versions(disk, DataFile::Vault);
        let unfinished = unfinished.unwrap_or_default().into_iter();
        let late = late.unwrap_or_default().into_iter();
        let late = late.chain(unfinished.filter(|name| has_content(disk, name)));
        warnings.extend(late.map(Warning::OldPasswordLeft));
        self.files.insert(DataFile::Vault, bytes);
        self.vault = Some(vault);
        Ok(warnings)
    }

    /// The vaults under former passwords, if a person agreed to delete all of them.
    fn agreed(&self, delete: &[String]) -> Result<Vec<String>, MasterError> {
        let older = extra_files(self.folder.disk.as_ref()).map_err(failed)?;
        let (agreed, others): (Vec<_>, Vec<_>) = older
            .older_password
            .into_iter()
            .partition(|name| delete.contains(name));
        if others.is_empty() {
            Ok(agreed)
        } else {
            Err(MasterError::FilesLeft(others))
        }
    }
}
