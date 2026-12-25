use std::fs::File;
use std::io;
use std::path::Path;

use super::Found;

pub(super) fn create(path: &Path) -> io::Result<File> {
    File::options().write(true).create_new(true).open(path)
}

/// Comes with the next change, together with the check for hard links.
pub(super) fn rename(_from: &Path, _to: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

/// Windows has no documented way for a program without special rights.
pub(super) fn sync_dir(_dir: &Path) -> io::Result<()> {
    Ok(())
}

pub(super) fn open_to_erase(path: &Path) -> io::Result<Found> {
    if path.is_symlink() {
        return Ok(Found::Link);
    }
    match File::options().write(true).open(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Found::Nothing),
        file => Ok(Found::File(file?)),
    }
}
