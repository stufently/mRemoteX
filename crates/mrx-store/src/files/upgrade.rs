//! Files of an older version. They are read as they are, and only a save writes the new version.
//! Before the first one the old file is kept as `<name>.v<version>`: the program that has
//! written it can still open that.

use std::io;

use super::DataFile;
use crate::disk::{Disk, new_name};
use crate::store::{free_name, set_aside};

/// The name of the copy that the first save makes.
fn copy_of_version(file: DataFile, version: u32) -> String {
    format!("{}.v{version}", file.name())
}

/// ".v1" and so on, after the name of a file.
pub(crate) fn is_old_version(end: &str) -> bool {
    let number = end.strip_prefix(".v").unwrap_or_default();
    !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
}

/// ".v1.new": a copy without its name yet. It can be cut.
pub(crate) fn is_unfinished_version(end: &str) -> bool {
    end.strip_suffix(".new").is_some_and(is_old_version)
}

/// Files from before an upgrade.
pub(crate) fn old_versions(disk: &dyn Disk, file: DataFile) -> io::Result<Vec<String>> {
    names_with(disk, file, is_old_version)
}

pub(crate) fn unfinished_versions(disk: &dyn Disk, file: DataFile) -> io::Result<Vec<String>> {
    names_with(disk, file, is_unfinished_version)
}

fn names_with(
    disk: &dyn Disk,
    file: DataFile,
    is_wanted: fn(&str) -> bool,
) -> io::Result<Vec<String>> {
    let mut names = disk.list()?;
    names.retain(|name| name.strip_prefix(file.name()).is_some_and(is_wanted));
    Ok(names)
}

/// Keeps `bytes`, the file as it was read. Another copy with this name stays, too, as
/// `<name>.outside-<time>`. So does a link: what it leads to is somebody else's, or the file that
/// is written next. After an error it is safe to call this again.
pub(crate) fn keep_old_version(
    disk: &mut dyn Disk,
    file: DataFile,
    version: u32,
    bytes: &[u8],
) -> io::Result<()> {
    let copy = copy_of_version(file, version);
    let is_kept = |disk: &dyn Disk| {
        matches!(disk.is_link(&copy), Ok(false))
            && matches!(disk.read(&copy), Ok(Some(kept)) if kept == bytes)
    };
    if is_kept(disk) {
        return Ok(());
    }
    if disk.is_link(&copy)? {
        // Also one that leads to nothing.
        let free = free_name(disk, file.name(), "outside")?;
        disk.rename(&copy, &free)?;
    } else {
        set_aside(disk, &copy, file, "outside")?;
    }
    disk.write_new(&copy, bytes)?;
    disk.rename(&new_name(&copy), &copy)?;
    // If this rename is lost all the same, `finish` does it again.
    disk.sync_dir()?;
    if is_kept(disk) {
        Ok(())
    } else {
        Err(io::Error::other(
            "the copy of the old file cannot be read back",
        ))
    }
}
