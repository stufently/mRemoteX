//! How files are written, so that a crash or a power loss leaves the old or the new one.
//!
//! What was synced is on the disk. A rename or a deletion that came after it can be lost,
//! in any combination, until `sync_dir`, and on Windows even then.

mod failing;
mod fingerprint;
mod real;

use std::io;

use crate::files::{DataFile, unfinished_versions};
pub use failing::FailingDisk;
pub use fingerprint::Fingerprint;
pub use real::RealDisk;

/// Longer files are neither read nor written.
pub const MAX_FILE: usize = 64 << 20;

/// The folder with the data. Names are names in this folder, never paths.
pub trait Disk: Send {
    /// None: there is no such file, or it is empty. An erased file is empty if its
    /// deletion was lost. Follows links.
    fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>>;

    /// Whether this is only another name of a file: a symbolic link, or one of several
    /// hard links. False if there is nothing with this name.
    fn is_link(&self, name: &str) -> io::Result<bool>;

    /// Writes `<name>.new` and waits until it is on the disk. Never writes through a link.
    fn write_new(&mut self, name: &str, bytes: &[u8]) -> io::Result<()>;

    /// Replaces a file that has the new name.
    fn rename(&mut self, from: &str, to: &str) -> io::Result<()>;

    /// Empties the file, waits until this is on the disk and deletes it. A file that is
    /// not there is erased already.
    fn erase(&mut self, name: &str) -> io::Result<Erased>;

    /// Of a file of any length. None: as with `read`.
    fn fingerprint(&self, name: &str) -> io::Result<Option<Fingerprint>> {
        Ok(self.read(name)?.as_deref().map(Fingerprint::of))
    }

    /// As `erase`, but only while the file has this content, or none any more. `expected` is
    /// None: only while it has none. The result is None if there is something else in it or if
    /// nobody can tell; then it stays. On a real disk nothing may come between the look and the
    /// erasing, so `RealDisk` does both through one open file.
    fn erase_if(
        &mut self,
        name: &str,
        expected: Option<&Fingerprint>,
    ) -> io::Result<Option<Erased>> {
        match self.fingerprint(name) {
            Ok(now) if now.is_none() || now.as_ref() == expected => self.erase(name).map(Some),
            Ok(_) | Err(_) => Ok(None),
        }
    }

    /// Makes renames and deletions last. Windows has no way to promise this.
    fn sync_dir(&mut self) -> io::Result<()>;

    /// The files in the folder, sorted.
    fn list(&self) -> io::Result<Vec<String>>;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Erased {
    Data,
    /// It was a link: only the name is gone, the content is also somewhere else.
    LinkOnly,
}

/// What `finish` could not clean up by itself.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Leftovers {
    /// Links that were removed. Their content is still somewhere else.
    pub links: Vec<String>,
    pub not_erased: Vec<String>,
}

pub fn new_name(name: &str) -> String {
    format!("{name}.new")
}

/// The previous copy of a file.
pub fn copy_name(name: &str) -> String {
    format!("{name}.bak")
}

/// Replaces the file and keeps the previous one as `<name>.bak`.
///
/// After an error the file is whole. It is the old one, unless only the last step has
/// failed, `sync_dir`: then it is the new one, and a power loss can still bring the old one
/// back. To know which, read it. It is safe to call this again, but if the new file was
/// there already, it is also the new `.bak`. A `.new` can be left for `finish`.
pub fn replace(disk: &mut dyn Disk, file: DataFile, bytes: &[u8]) -> io::Result<()> {
    if bytes.len() > MAX_FILE {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    let name = file.name();
    disk.write_new(name, bytes)?;
    if let Some(current) = disk.read(name)? {
        let copy = copy_name(name);
        disk.write_new(&copy, &current)?;
        disk.rename(&new_name(&copy), &copy)?;
    }
    disk.rename(&new_name(name), name)?;
    disk.sync_dir()
}

/// Ends a `replace` that was interrupted. If there is no file but a whole `.new`, that
/// is the file. Otherwise the `.new` is erased. The same for a copy of an older version: the
/// new file can be there without it if its rename was lost. A link is never the file: its content
/// belongs to somebody else, so only the name is removed. The caller decides for which files: next
/// to a `vault.mrx` the open files must not be touched before the password is right.
pub fn finish(disk: &mut dyn Disk, file: DataFile) -> io::Result<Leftovers> {
    let name = file.name();
    let mut unfinished = vec![new_name(&copy_name(name))];
    let mut new_files = vec![new_name(name)];
    new_files.extend(unfinished_versions(disk, file)?);
    for new in new_files {
        let name = new.strip_suffix(".new").unwrap_or(name);
        if read_or_empty(disk, name)?.is_none()
            && !disk.is_link(&new)?
            && read_or_empty(disk, &new)?.is_some_and(|new| file.is_whole(&new))
        {
            disk.rename(&new, name)?;
            disk.sync_dir()?;
        } else {
            unfinished.push(new);
        }
    }

    let mut left = Leftovers::default();
    for name in unfinished {
        match disk.erase(&name) {
            Ok(Erased::Data) => {}
            Ok(Erased::LinkOnly) => left.links.push(name),
            Err(_) => left.not_erased.push(name),
        }
    }
    Ok(left)
}

/// A file that is too long is there, but it is not whole: this program did not write it.
fn read_or_empty(disk: &dyn Disk, name: &str) -> io::Result<Option<Vec<u8>>> {
    match disk.read(name) {
        Err(error) if error.kind() == io::ErrorKind::FileTooLarge => Ok(Some(Vec::new())),
        found => found,
    }
}
