//! Files that can be read without the master password: what is left next to a vault.
//!
//! The vault has a list of the open files that it was made from, with their sums. Only if
//! every open file that is there matches the list, they are leftovers of this program and
//! go. Otherwise they can be newer than the vault, and a person decides.

mod extra;

use std::collections::BTreeMap;
use std::io;

use sha2::{Digest, Sha256};

use crate::disk::{Disk, Erased, new_name};
use crate::files::{DataFile, Sums, is_old_version, is_unfinished_version};
use crate::store::Warning;
pub use extra::ExtraFiles;
pub(crate) use extra::{ASIDE, extra_files, late_vaults, vault_remains};

const OPEN: [DataFile; 4] = [
    DataFile::Connections,
    DataFile::Session,
    DataFile::KnownHosts,
    DataFile::Secrets,
];

/// The files that have data, with their sums. None: too long to be read.
pub(crate) type Contents = BTreeMap<String, Option<[u8; 32]>>;

/// The open files of a folder. Looking for them needs no password and changes nothing.
pub(crate) struct OpenFiles {
    /// In the order in which they are erased.
    names: Vec<(DataFile, String)>,
    data: Contents,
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
            // as the file. The same for a copy of an older version.
            names.sort_by_key(|name| (*name == main, *name != new, !name.ends_with(".new")));
            for name in names {
                if !name.ends_with(".new") {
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

    pub(crate) fn contents(&self) -> &Contents {
        &self.data
    }

    /// Also those without data: what an interrupted write has left.
    pub(crate) fn names(&self) -> impl Iterator<Item = (DataFile, &str)> {
        self.names.iter().map(|(file, name)| (*file, name.as_str()))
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

    /// Whether the vault with this list has all that is in them.
    pub(crate) fn match_list(&self, list: &Sums) -> bool {
        self.first_other(list).is_none()
    }

    /// One with something that the vault with this list does not have. A `.new` that stands
    /// for its file can also be the file of the list, before the rename.
    pub(crate) fn first_other(&self, list: &Sums) -> Option<&str> {
        let mut others = self.data.iter().filter(|(name, sum)| {
            let main = name.strip_suffix(".new").unwrap_or(name);
            let listed = [name, main].map(|name| list.get(name));
            sum.is_none() || !listed.contains(&sum.as_ref())
        });
        others.next().map(|(name, _)| name.as_str())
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
    left(disk, list).next().is_some()
}

/// The files of the list that are there, also those that were not written to the end.
pub(crate) fn left(disk: &dyn Disk, list: &Sums) -> impl Iterator<Item = String> {
    let names = list.keys().flat_map(|name| [name.clone(), new_name(name)]);
    names.filter(|name| has_content(disk, name))
}

/// Which file a name belongs to, and what comes after the name of that file.
pub(crate) fn split(name: &str) -> Option<(DataFile, &str)> {
    let mut files = OPEN.into_iter().chain([DataFile::Vault]);
    files.find_map(|file| Some((file, name.strip_prefix(file.name())?)))
}

fn is_open_file(name: &str, main: &str) -> bool {
    let end = name.strip_prefix(main);
    end.is_some_and(|end| {
        let is_own = matches!(end, "" | ".bak" | ".new" | ".bak.new");
        is_own || is_old_version(end) || is_unfinished_version(end)
    })
}

/// An emptied file has nothing. One that cannot be read can have something.
pub(crate) fn has_content(disk: &dyn Disk, name: &str) -> bool {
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
