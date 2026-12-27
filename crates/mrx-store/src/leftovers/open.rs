//! The open files of a folder: what is in them, and how they go.

use std::collections::BTreeMap;
use std::io;

use super::{OPEN, ShownFile, split};
use crate::disk::{Disk, Erased, Fingerprint, new_name};
use crate::files::{DataFile, Sums, is_old_version, is_unfinished_version};
use crate::store::Warning;

/// The files that have data.
pub(crate) type Contents = BTreeMap<String, Content>;

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Content {
    pub(crate) sum: Fingerprint,
    /// To be read, and so to be a file of this program.
    pub(crate) too_long: bool,
}

/// Deletes a file, or gives None if there is something else in it.
type Erase = fn(&mut dyn Disk, &str, Option<&Content>) -> io::Result<Option<Erased>>;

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
                    let content = content(disk, &name).map_err(failed)?;
                    found
                        .data
                        .extend(content.map(|found| (name.clone(), found)));
                }
                found.names.push((file, name));
            }
            if !found.data.contains_key(main) && !disk.is_link(&new).map_err(failed)? {
                let content = whole_new(disk, file, &new).map_err(failed)?;
                found.data.extend(content.map(|found| (new, found)));
            }
        }
        Ok(found)
    }

    /// The names of those that have data.
    pub(crate) fn data(&self) -> Vec<String> {
        self.data.keys().cloned().collect()
    }

    /// The same, for a question.
    pub(crate) fn shown(&self) -> Vec<ShownFile> {
        let data = self.data.iter();
        data.map(|(name, content)| ShownFile::new(name.clone(), content.sum))
            .collect()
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
        let sum = |(name, content): (&String, &Content)| {
            if content.too_long {
                let file = split(name).map_or(DataFile::Connections, |(file, _)| file);
                return Err((file, io::ErrorKind::FileTooLarge.into()));
            }
            Ok((name.clone(), content.sum.0))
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
        let mut others = self.data.iter().filter(|(name, content)| {
            let main = name.strip_suffix(".new").unwrap_or(name);
            let listed = [name, main].map(|name| list.get(name));
            content.too_long || !listed.contains(&Some(&content.sum.0))
        });
        others.next().map(|(name, _)| name.as_str())
    }

    /// The content is emptied first, so it does not matter if the deletions are lost.
    pub(crate) fn erase(self, disk: &mut dyn Disk, warnings: &mut Vec<Warning>) {
        self.erase_with(disk, warnings, |disk, name, _| disk.erase(name).map(Some));
    }

    /// The same, but each file goes only if nothing else is in it by now. The first one with
    /// something else ends this, and its name is the result.
    pub(crate) fn erase_unchanged(
        self,
        disk: &mut dyn Disk,
        warnings: &mut Vec<Warning>,
    ) -> Option<String> {
        self.erase_with(disk, warnings, |disk, name, content| match content {
            // Of an interrupted write.
            None if name.ends_with(".new") => disk.erase(name).map(Some),
            content => disk.erase_if(name, content.map(|content| &content.sum)),
        })
    }

    fn erase_with(
        self,
        disk: &mut dyn Disk,
        warnings: &mut Vec<Warning>,
        erase: Erase,
    ) -> Option<String> {
        let mut stuck = None;
        let mut changed = None;
        for (file, name) in self.names {
            let is_main = name == file.name();
            let erased = if is_main && stuck == Some(file) {
                // The `.new` would take its place.
                Err(io::ErrorKind::ResourceBusy.into())
            } else {
                erase(disk, &name, self.data.get(&name))
            };
            match erased {
                Ok(Some(Erased::Data)) => {}
                Ok(Some(Erased::LinkOnly)) => warnings.push(Warning::LinkRemoved(name)),
                Ok(None) => {
                    changed = Some(name);
                    break;
                }
                Err(_) => {
                    if name == new_name(file.name()) {
                        stuck = Some(file);
                    }
                    warnings.push(Warning::OpenFileLeft(name));
                }
            }
        }
        let _ = disk.sync_dir();
        changed
    }
}

fn is_open_file(name: &str, main: &str) -> bool {
    let end = name.strip_prefix(main);
    end.is_some_and(|end| {
        let is_own = matches!(end, "" | ".bak" | ".new" | ".bak.new");
        is_own || is_old_version(end) || is_unfinished_version(end)
    })
}

/// None: there is nothing in it.
fn content(disk: &dyn Disk, name: &str) -> io::Result<Option<Content>> {
    let (sum, too_long) = match disk.read(name) {
        Err(error) if error.kind() == io::ErrorKind::FileTooLarge => {
            (disk.fingerprint(name)?, true)
        }
        content => (content?.as_deref().map(Fingerprint::of), false),
    };
    Ok(sum.map(|sum| Content { sum, too_long }))
}

/// An interrupted save whose rename is missing. If it was cut, it is no data.
fn whole_new(disk: &dyn Disk, file: DataFile, new: &str) -> io::Result<Option<Content>> {
    match disk.read(new) {
        Err(error) if error.kind() == io::ErrorKind::FileTooLarge => Ok(None),
        content => {
            let content = content?.filter(|content| file.is_whole(content));
            Ok(content.map(|content| Content {
                sum: Fingerprint::of(&content),
                too_long: false,
            }))
        }
    }
}
