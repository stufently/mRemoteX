use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

use super::Found;

/// For this user only. Fails if the name is taken, also by a link.
pub(super) fn create(path: &Path) -> io::Result<File> {
    let mut options = File::options();
    options.write(true).create_new(true).mode(0o600).open(path)
}

pub(super) fn rename(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)
}

pub(super) fn open_to_read(path: &Path) -> io::Result<File> {
    File::open(path)
}

pub(super) fn sync_dir(dir: &Path) -> io::Result<()> {
    File::open(dir)?.sync_all()
}

pub(super) fn is_link(path: &Path) -> io::Result<bool> {
    let named = fs::symlink_metadata(path)?;
    Ok(named.is_symlink() || (named.is_file() && named.nlink() != 1))
}

pub(super) fn open_to_erase(path: &Path) -> io::Result<Found> {
    find(path, File::options().write(true))
}

pub(super) fn open_to_compare(path: &Path) -> io::Result<Found> {
    find(path, File::options().read(true).write(true))
}

fn find(path: &Path, options: &OpenOptions) -> io::Result<Found> {
    let named = match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Found::Nothing),
        named => named?,
    };
    if named.is_symlink() {
        return Ok(Found::Link);
    }
    if !named.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a file"));
    }
    let file = options.open(path)?;
    let opened = file.metadata()?;
    // Somebody could have put a link there since.
    if (opened.dev(), opened.ino()) != (named.dev(), named.ino()) {
        return Err(io::Error::other("the file was replaced meanwhile"));
    }
    if opened.nlink() == 1 {
        Ok(Found::File(file))
    } else {
        Ok(Found::Link)
    }
}
