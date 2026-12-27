//! Files that can be read without the master password: what is left next to a vault.
//!
//! The vault has a list of the open files that it was made from, with their sums. Only if
//! every open file that is there matches the list, they are leftovers of this program and
//! go. Otherwise they can be newer than the vault, and a person decides.

mod extra;
mod open;
mod shown;
mod to_erase;

use crate::disk::{Disk, new_name};
use crate::files::{DataFile, Sums};
pub use extra::ExtraFiles;
pub(crate) use extra::{ASIDE, Remains, extra_files, late_vaults, vault_remains};
pub(crate) use open::{Contents, OpenFiles};
pub use shown::ShownFile;
pub(crate) use shown::agreed;
pub(crate) use to_erase::{find_to_erase, to_ask};

const OPEN: [DataFile; 4] = [
    DataFile::Connections,
    DataFile::Session,
    DataFile::KnownHosts,
    DataFile::Secrets,
];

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

/// An emptied file has nothing. One that cannot be read can have something.
pub(crate) fn has_content(disk: &dyn Disk, name: &str) -> bool {
    !matches!(disk.read(name), Ok(None))
}
