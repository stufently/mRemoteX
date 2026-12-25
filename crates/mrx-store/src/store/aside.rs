//! Files that are kept under another name, with the time.

use std::io;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::disk::Disk;
use crate::files::DataFile;

/// Whether there is anything with this name. An empty file is nothing.
pub(crate) fn exists(disk: &dyn Disk, name: &str) -> io::Result<bool> {
    match disk.read(name) {
        Err(error) if error.kind() == io::ErrorKind::FileTooLarge => Ok(true),
        found => Ok(found?.is_some()),
    }
}

/// Renames `name`, which is the file or a copy of it, to `<file>.<why>-<time>`. Replaces
/// nothing. Does nothing if there is no such file.
pub(crate) fn set_aside(
    disk: &mut dyn Disk,
    name: &str,
    file: DataFile,
    why: &str,
) -> io::Result<()> {
    if !exists(disk, name)? {
        return Ok(());
    }
    let free = free_name(disk, file, why)?;
    disk.rename(name, &free)
}

/// `<file>.<why>-<time>`, which no file has.
pub(crate) fn free_name(disk: &dyn Disk, file: DataFile, why: &str) -> io::Result<String> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let first = format!("{}.{why}-{}", file.name(), time(now.unwrap_or_default()));
    let taken = disk.list()?;
    let mut free = first.clone();
    let mut number = 2;
    while taken.contains(&free) {
        free = format!("{first}-{number}");
        number += 1;
    }
    Ok(free)
}

/// In UTC, such as "2026-12-25_20-21-02". Windows allows no colon in a name.
pub(super) fn time(since_1970: Duration) -> String {
    let seconds = since_1970.as_secs();
    let (mut days, seconds) = (seconds / 86_400, seconds % 86_400);
    let mut year = 1970;
    while days >= days_in(year) {
        days -= days_in(year);
        year += 1;
    }
    let february = days_in(year) - 337;
    let mut month = 1;
    for length in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30] {
        if days < length {
            break;
        }
        days -= length;
        month += 1;
    }
    let (hour, minute, second) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    let day = days + 1;
    format!("{year}-{month:02}-{day:02}_{hour:02}-{minute:02}-{second:02}")
}

fn days_in(year: u64) -> u64 {
    let leap = year.is_multiple_of(4) && !year.is_multiple_of(100) || year.is_multiple_of(400);
    365 + u64::from(leap)
}
