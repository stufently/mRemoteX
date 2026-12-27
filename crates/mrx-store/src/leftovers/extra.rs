//! Files that the program has kept under another name.

use std::io;

use super::{has_content, split};
use crate::disk::Disk;
use crate::files::{DataFile, is_old_version};

/// Files that were kept under another name, with the reason and the time.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ExtraFiles {
    /// The tree, tabs and server keys: anybody can read them.
    pub readable: Vec<String>,
    /// Passwords, encrypted for a Windows account and not with a master password.
    pub encrypted: Vec<String>,
    /// Vaults that a former master password can open.
    pub older_password: Vec<String>,
}

/// Files that a transition does not take along.
pub(crate) fn extra_files(disk: &dyn Disk) -> io::Result<ExtraFiles> {
    let mut extra = ExtraFiles::default();
    for name in disk.list()? {
        let Some((file, end)) = split(&name) else {
            continue;
        };
        let aside = |reasons: &[&str]| reasons.iter().any(|reason| end.starts_with(reason));
        let list = match file {
            DataFile::Secrets if aside(&[".outside-", ".damaged-", ".unreadable-"]) => {
                &mut extra.encrypted
            }
            DataFile::Vault
                if aside(&[".outside-", ".damaged-", ".locked-"]) || is_old_version(end) =>
            {
                &mut extra.older_password
            }
            DataFile::Connections | DataFile::Session | DataFile::KnownHosts
                if aside(&[".outside-", ".damaged-"]) =>
            {
                &mut extra.readable
            }
            _ => continue,
        };
        if has_content(disk, &name) {
            list.push(name);
        }
    }
    Ok(extra)
}
