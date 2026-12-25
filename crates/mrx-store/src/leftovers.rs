//! Files that can be read without the master password: what is left next to a vault.
//!
//! The vault has a list of the open files that it was made from, with their sums. Only if
//! every open file that is there matches the list, they are leftovers of this program and
//! go. Otherwise they can be newer than the vault, and a person decides.

use std::collections::BTreeMap;
use std::io;

use sha2::{Digest, Sha256};

use crate::disk::{Disk, Erased, copy_name, new_name};
use crate::files::{DataFile, Sums};
use crate::store::Warning;

const OPEN: [DataFile; 4] = [
    DataFile::Connections,
    DataFile::Session,
    DataFile::KnownHosts,
    DataFile::Secrets,
];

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

/// The open files of a folder. Looking for them needs no password and changes nothing.
pub(crate) struct OpenFiles {
    /// In the order in which they are erased.
    names: Vec<(DataFile, String)>,
    /// Those that have data, with their sums. None: too long to be read.
    data: BTreeMap<String, Option<[u8; 32]>>,
}

impl OpenFiles {
    pub(crate) fn find(disk: &dyn Disk) -> Result<Self, (DataFile, io::Error)> {
        let mut found = Self {
            names: Vec::new(),
            data: BTreeMap::new(),
        };
        for file in OPEN {
            let failed = |error| (file, error);
            let (main, new) = (file.name(), new_name(file.name()));
            let mut names = disk.list().map_err(failed)?;
            names.retain(|name| is_open_file(name, main));
            // The `.new` goes first and the file itself last: a `.new` alone would count
            // as the file.
            names.sort_by_key(|name| (*name == main, *name != new));
            for name in names {
                if name != new && name != new_name(&copy_name(main)) {
                    let sum = sum(disk, &name).map_err(failed)?;
                    found.data.extend(sum.map(|sum| (name.clone(), sum)));
                }
                found.names.push((file, name));
            }
            if !found.data.contains_key(main) && !disk.is_link(&new).map_err(failed)? {
                let sum = whole_new(disk, file, &new).map_err(failed)?;
                found.data.extend(sum.map(|sum| (new, Some(sum))));
            }
        }
        Ok(found)
    }

    /// The names of those that have data.
    pub(crate) fn data(&self) -> Vec<String> {
        self.data.keys().cloned().collect()
    }

    /// An error for one that is too long to be read.
    pub(crate) fn sums(&self) -> Result<Sums, (DataFile, io::Error)> {
        let sum = |(name, sum): (&String, &Option<_>)| {
            let file = split(name).map_or(DataFile::Connections, |(file, _)| file);
            let sum = sum.ok_or_else(|| (file, io::ErrorKind::FileTooLarge.into()))?;
            Ok((name.clone(), sum))
        };
        self.data.iter().map(sum).collect()
    }

    /// Whether the vault with this list has all that is in them. A `.new` that stands for
    /// its file can also be the file of the list, before the rename.
    pub(crate) fn match_list(&self, list: &Sums) -> bool {
        self.data.iter().all(|(name, sum)| {
            let main = name.strip_suffix(".new").unwrap_or(name);
            let listed = [name, main].map(|name| list.get(name));
            sum.is_some() && listed.contains(&sum.as_ref())
        })
    }

    /// The content is emptied first, so it does not matter if the deletions are lost.
    pub(crate) fn erase(self, disk: &mut dyn Disk, warnings: &mut Vec<Warning>) {
        let mut stuck = None;
        for (file, name) in self.names {
            let is_main = name == file.name();
            let erased = if is_main && stuck == Some(file) {
                // The `.new` would take its place.
                Err(io::ErrorKind::ResourceBusy.into())
            } else {
                disk.erase(&name)
            };
            match erased {
                Ok(Erased::Data) => {}
                Ok(Erased::LinkOnly) => warnings.push(Warning::LinkRemoved(name)),
                Err(_) => {
                    if name == new_name(file.name()) {
                        stuck = Some(file);
                    }
                    warnings.push(Warning::OpenFileLeft(name));
                }
            }
        }
        let _ = disk.sync_dir();
    }
}

/// Whether the list is still needed: a file of it is there.
pub(crate) fn any_left(disk: &dyn Disk, list: &Sums) -> bool {
    let mut names = list.keys().flat_map(|name| [name.clone(), new_name(name)]);
    names.any(|name| has_content(disk, &name))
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

/// Which file a name belongs to, and what comes after the name of that file.
pub(crate) fn split(name: &str) -> Option<(DataFile, &str)> {
    let mut files = OPEN.into_iter().chain([DataFile::Vault]);
    files.find_map(|file| Some((file, name.strip_prefix(file.name())?)))
}

fn is_open_file(name: &str, main: &str) -> bool {
    let end = name.strip_prefix(main);
    end.is_some_and(|end| matches!(end, "" | ".bak" | ".new" | ".bak.new") || is_old_version(end))
}

/// ".v1" and so on: the file before an upgrade.
fn is_old_version(end: &str) -> bool {
    let number = end.strip_prefix(".v").unwrap_or_default();
    !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
}

/// An emptied file has nothing. One that cannot be read can have something.
fn has_content(disk: &dyn Disk, name: &str) -> bool {
    !matches!(disk.read(name), Ok(None))
}

/// None: no content. Some(None): too long.
fn sum(disk: &dyn Disk, name: &str) -> io::Result<Option<Option<[u8; 32]>>> {
    match disk.read(name) {
        Err(error) if error.kind() == io::ErrorKind::FileTooLarge => Ok(Some(None)),
        content => Ok(content?.map(|content| Some(Sha256::digest(&content).into()))),
    }
}

/// An interrupted save whose rename is missing. If it was cut, it is no data.
fn whole_new(disk: &dyn Disk, file: DataFile, new: &str) -> io::Result<Option<[u8; 32]>> {
    match disk.read(new) {
        Err(error) if error.kind() == io::ErrorKind::FileTooLarge => Ok(None),
        content => {
            let content = content?.filter(|content| file.is_whole(content));
            Ok(content.map(|content| Sha256::digest(&content).into()))
        }
    }
}
