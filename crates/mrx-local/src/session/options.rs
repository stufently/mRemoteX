//! What is the same for a shell on every system.

use std::io;
use std::path::{Path, PathBuf};

/// The same as in an SSH session, which has no COLORTERM either.
pub(super) const TERM: (&str, &str) = ("TERM", "xterm-256color");

/// Only a full path: the system must not look for the program in `PATH`.
pub(super) fn check(program: &Path) -> io::Result<()> {
    match program.is_absolute() && program.is_file() {
        true => Ok(()),
        false => Err(io::Error::other("the program was not found")),
    }
}

/// The working folder. Otherwise the shell would start in the folder of this program.
pub(super) fn home() -> Option<PathBuf> {
    std::env::home_dir().filter(|home| home.is_dir())
}

/// Columns and rows that every system takes: Windows knows only 1 to 32767.
pub(super) fn possible((cols, rows): (u16, u16)) -> (u16, u16) {
    let limit = |cells: u16| cells.clamp(1, i16::MAX as u16);
    (limit(cols), limit(rows))
}
