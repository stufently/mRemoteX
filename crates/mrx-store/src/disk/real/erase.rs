//! Deleting files.

use std::fs::{self, File};
use std::io;
use std::path::Path;

use super::{Found, open, system};
use crate::disk::{Erased, Fingerprint};

pub(super) fn erase(path: &Path) -> io::Result<Erased> {
    let erased = match system::open_to_erase(path)? {
        Found::Nothing => return Ok(Erased::Data),
        Found::Link => Erased::LinkOnly,
        Found::File(file) => {
            empty(&file)?;
            Erased::Data
        }
    };
    fs::remove_file(path)?;
    Ok(erased)
}

/// See `Disk::erase_if`. The content is compared and emptied through one open file. On Windows
/// nobody else can write, delete or replace it meanwhile. Unix has no such lock: what a program
/// writes into this very file between the two is lost.
pub(super) fn erase_if(path: &Path, expected: Option<&Fingerprint>) -> io::Result<Option<Erased>> {
    let is_expected = |now: Option<Fingerprint>| now.is_none() || now.as_ref() == expected;
    let look = || open(path)?.map_or(Ok(None), Fingerprint::of_file);
    let mut file = match system::open_to_compare(path) {
        Ok(Found::Nothing) => return Ok(Some(Erased::Data)),
        // The content is somebody else's and stays, so only the name is at stake.
        Ok(Found::Link) if look().is_ok_and(is_expected) => {
            fs::remove_file(path)?;
            return Ok(Some(Erased::LinkOnly));
        }
        Ok(Found::Link) => return Ok(None),
        Ok(Found::File(file)) => file,
        // The right one, but it cannot be erased, or nobody knows which one.
        Err(error) if look().is_ok_and(is_expected) => return Err(error),
        Err(_) => return Ok(None),
    };
    if !Fingerprint::of_file(&mut file).is_ok_and(is_expected) {
        return Ok(None);
    }
    empty(&file)?;
    drop(file);
    // The name can only go after the file is closed. A file that has taken the name by now stays.
    // One that takes it between this look and the next line is deleted: no function of Rust
    // deletes the name of an open file.
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Some(Erased::Data)),
        now => {
            let now = now?;
            if !now.is_file() || now.len() != 0 {
                return Ok(None);
            }
        }
    }
    fs::remove_file(path)?;
    Ok(Some(Erased::Data))
}

fn empty(file: &File) -> io::Result<()> {
    file.set_len(0)?;
    file.sync_all()
}
