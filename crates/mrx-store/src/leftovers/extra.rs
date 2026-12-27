//! Files that the program has kept under another name.

use std::io;

use super::{ShownFile, has_content, split};
use crate::disk::Disk;
use crate::files::{
    DataFile, is_old_version, is_unfinished_version, old_versions, unfinished_versions,
};
use crate::store::Warning;

/// What comes after `vault.mrx` in a vault that was put aside.
pub(crate) const ASIDE: [&str; 3] = [".outside-", ".damaged-", ".locked-"];

/// Files that were kept under another name, with the reason and the time.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ExtraFiles {
    /// The tree, tabs and server keys: anybody can read them.
    pub readable: Vec<ShownFile>,
    /// Passwords, encrypted for a Windows account and not with a master password.
    pub encrypted: Vec<String>,
    /// Vaults that a former master password can open.
    pub older_password: Vec<ShownFile>,
    /// Those of them from before an upgrade. Turning on asks about these, too.
    pub older_version: Vec<ShownFile>,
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
            // These always stay.
            DataFile::Secrets if aside(&[".outside-", ".damaged-", ".unreadable-"]) => {
                if has_content(disk, &name) {
                    extra.encrypted.push(name);
                }
                continue;
            }
            DataFile::Vault if aside(&ASIDE) || is_old_version(end) => &mut extra.older_password,
            DataFile::Connections | DataFile::Session | DataFile::KnownHosts
                if aside(&[".outside-", ".damaged-"]) =>
            {
                &mut extra.readable
            }
            _ => continue,
        };
        list.extend(ShownFile::find(disk, name));
    }
    let is_older =
        |file: &&ShownFile| split(file.name()).is_some_and(|(_, end)| is_old_version(end));
    extra.older_version = extra
        .older_password
        .iter()
        .filter(is_older)
        .cloned()
        .collect();
    Ok(extra)
}

/// Copies of a vault from before an upgrade that nobody has to be asked about.
pub(crate) struct Remains {
    /// They have no name yet.
    pub(crate) unfinished: Vec<String>,
    /// Perhaps only for this start: a power loss can bring the content back.
    pub(crate) emptied: Vec<String>,
}

pub(crate) fn vault_remains(disk: &dyn Disk) -> io::Result<Remains> {
    let mut emptied = old_versions(disk, DataFile::Vault)?;
    emptied.retain(|name| !has_content(disk, name));
    Ok(Remains {
        unfinished: unfinished_versions(disk, DataFile::Vault)?,
        emptied,
    })
}

/// After a transition: vaults that a former password can open and nobody was asked about,
/// because they came meanwhile. `aside`: which others count besides those from before an upgrade.
/// No list is no error: the new password counts.
pub(crate) fn late_vaults(disk: &dyn Disk, aside: &[&str]) -> Vec<Warning> {
    let mut late: Vec<String> = Vec::new();
    for name in disk.list().unwrap_or_default() {
        let Some((DataFile::Vault, end)) = split(&name) else {
            continue;
        };
        // The next start would give it the name of a copy, and somebody can do so right now.
        let finished = is_unfinished_version(end).then(|| name.trim_end_matches(".new"));
        if finished.is_none()
            && !is_old_version(end)
            && !aside.iter().any(|reason| end.starts_with(reason))
        {
            continue;
        }
        let mut names = [Some(name.as_str()), finished].into_iter().flatten();
        if let Some(found) = names.find(|name| has_content(disk, name))
            && !late.iter().any(|name| name == found)
        {
            late.push(found.to_owned());
        }
    }
    late.into_iter().map(Warning::OldPasswordLeft).collect()
}
