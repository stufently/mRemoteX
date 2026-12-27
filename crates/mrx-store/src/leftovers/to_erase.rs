//! The open files as a new start without the password sees them: nobody can compare them with the
//! list in the vault, so a person has to agree to all that can be data.

use std::io;

use super::open::names_of;
use super::{OPEN, ShownFile};
use crate::disk::{Disk, Erased, Fingerprint, new_name};
use crate::files::DataFile;

pub(crate) struct ToErase {
    pub(crate) file: DataFile,
    pub(crate) name: String,
    found: Found,
}

enum Found {
    Nothing,
    /// Of an interrupted write of this program. Goes without a question.
    Rest(Fingerprint),
    Data(Fingerprint),
    /// It can be anything.
    Unreadable,
}

/// In the order in which they are erased.
pub(crate) fn find_to_erase(disk: &dyn Disk) -> io::Result<Vec<ToErase>> {
    let mut all = Vec::new();
    for file in OPEN {
        for name in names_of(disk, file)? {
            let found = look(disk, file, &name);
            all.push(ToErase { file, name, found });
        }
    }
    Ok(all)
}

/// What a person has to agree to. `shown`: what the last question was about. If it had a file, the
/// answer counts only for what was in it, also if by now it looks like the rest of a write.
pub(crate) fn to_ask(files: &[ToErase], shown: &[ShownFile]) -> Vec<ShownFile> {
    let ask = |file: &ToErase| {
        let name = &file.name;
        match file.found {
            Found::Nothing => None,
            Found::Rest(_) if !shown.iter().any(|shown| shown.name() == name) => None,
            Found::Rest(sum) | Found::Data(sum) => Some(ShownFile::new(name.clone(), Some(sum))),
            Found::Unreadable => Some(ShownFile::new(name.clone(), None)),
        }
    };
    let mut asked: Vec<_> = files.iter().filter_map(ask).collect();
    asked.sort_by(|a, b| a.name().cmp(b.name()));
    asked
}

impl ToErase {
    /// Only what was found. See `Disk::erase_if`.
    pub(crate) fn erase(&self, disk: &mut dyn Disk) -> io::Result<Option<Erased>> {
        match &self.found {
            Found::Nothing => disk.erase_if(&self.name, None),
            Found::Rest(sum) | Found::Data(sum) => disk.erase_if(&self.name, Some(sum)),
            Found::Unreadable => Ok(None),
        }
    }

    pub(crate) fn has_content(&self) -> bool {
        !matches!(self.found, Found::Nothing)
    }
}

fn look(disk: &dyn Disk, file: DataFile, name: &str) -> Found {
    let content = match disk.read(name) {
        Ok(Some(content)) => content,
        Ok(None) => return Found::Nothing,
        // This program did not write it, whatever its name is.
        Err(error) if error.kind() == io::ErrorKind::FileTooLarge => {
            return match disk.fingerprint(name) {
                Ok(sum) => sum.map_or(Found::Nothing, Found::Data),
                Err(_) => Found::Unreadable,
            };
        }
        Err(_) => return Found::Unreadable,
    };
    // An interrupted save whose rename is missing is the file, if it is whole. Also next to a
    // file that cannot be read: that one can be empty or older.
    let is_file = || {
        let has_file = || matches!(disk.read(file.name()), Ok(Some(_)));
        name == new_name(file.name()) && !has_file() && file.is_whole(&content)
    };
    let sum = Fingerprint::of(&content);
    if name.ends_with(".new") && !is_file() {
        Found::Rest(sum)
    } else {
        Found::Data(sum)
    }
}
