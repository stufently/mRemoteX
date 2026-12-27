//! The files. Only regular ones are opened, none on the network, and not without an end:
//! the paths stand in a file that somebody else can have written.

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use super::expand::{local, pieces};
use super::glob::{Found, Part, is_missing};
use super::{Machine, SshConfigError, glob};

/// Of all files together. One that is included twice counts twice.
const MAX_BYTES: usize = 1024 * 1024;
const MAX_FILES: usize = 1000;
/// Entries of folders and files to look for, for all paths together. More are refused.
const MAX_ENTRIES: usize = 10_000;

pub(super) struct Files<'a> {
    machine: &'a Machine,
    bytes: usize,
    files: usize,
    entries: usize,
}

/// It is on the network, not a file, or too much to look for.
pub(super) struct Refused;

impl<'a> Files<'a> {
    pub(super) fn new(machine: &'a Machine) -> Self {
        Self {
            machine,
            bytes: MAX_BYTES,
            files: MAX_FILES,
            entries: MAX_ENTRIES,
        }
    }

    /// The paths that an `Include` means. They can be missing.
    pub(super) fn paths(&mut self, text: &str) -> Result<Found, Refused> {
        let home = self.machine.home.to_str().ok_or(Refused)?;
        // The others depend on the server.
        let tokens = [('d', home), ('u', &self.machine.user)];
        let pieces = pieces(text, &tokens, Some(self.machine)).ok_or(Refused)?;
        let home = slashes(&local(home));
        // Every sign, and whether it stands in the file: only those can make a pattern.
        let signs = pieces.iter().flat_map(|piece| {
            let signs = piece.text.chars();
            signs.map(|sign| (slash(sign), piece.is_written))
        });
        let signs: Vec<(char, bool)> = signs.collect();
        let text: String = signs.iter().map(|(sign, _)| sign).collect();
        let (before, skipped) = match text.strip_prefix('~') {
            Some(rest) if rest.is_empty() || rest.starts_with('/') => (home.clone(), 1),
            Some(_) => return Err(Refused),
            None if is_absolute(&text) => (String::new(), 0),
            None => (format!("{home}/.ssh/"), 0),
        };
        let path = format!("{before}{}", &text[skipped..]);
        // Whoever has the home folder on the network has these files there, too.
        let is_at_home = path
            .strip_prefix(&home)
            .is_some_and(|rest| rest.starts_with('/'));
        if path.starts_with("//") && !(is_at_home && home.starts_with("//")) {
            return Err(Refused);
        }
        if cfg!(windows) && path.split('/').any(is_device) {
            return Err(Refused);
        }
        let mut all: Vec<_> = before.chars().map(|sign| (sign, false)).collect();
        all.extend(&signs[skipped..]);
        let parts = all.split(|(sign, _)| *sign == '/').map(part);
        let parts = parts.collect::<Result<Vec<_>, _>>()?;
        let found = glob::paths(&parts, &mut self.entries);
        found.map_err(|glob::TooMany| Refused)
    }

    /// None: there is no such file.
    pub(super) fn read(&mut self, path: &Path) -> Result<Option<Vec<u8>>, ReadError> {
        // To look for one that is missing is work, too.
        self.entries = self.entries.checked_sub(1).ok_or(ReadError::Refused)?;
        // Before it is opened: that alone can wait for ever at a pipe.
        match fs::metadata(path) {
            Ok(data) if data.is_file() => {}
            Err(error) if is_missing(error.kind()) => return Ok(None),
            Ok(_) | Err(_) => return Err(ReadError::Refused),
        }
        self.files = self.files.checked_sub(1).ok_or(ReadError::TooBig)?;
        let file = File::open(path).map_err(|_| ReadError::Refused)?;
        let mut bytes = Vec::new();
        let most = self.bytes as u64 + 1;
        let read = file.take(most).read_to_end(&mut bytes);
        read.map_err(|_| ReadError::Refused)?;
        self.bytes = self
            .bytes
            .checked_sub(bytes.len())
            .ok_or(ReadError::TooBig)?;
        Ok(Some(bytes))
    }
}

pub(super) enum ReadError {
    Refused,
    TooBig,
}

impl From<ReadError> for SshConfigError {
    fn from(error: ReadError) -> Self {
        match error {
            ReadError::Refused => Self::Unreadable,
            ReadError::TooBig => Self::TooBig,
        }
    }
}

/// The signs between two `/`.
fn part(signs: &[(char, bool)]) -> Result<Part, Refused> {
    let has = |wanted: &[char], written: bool| {
        let mut signs = signs.iter();
        signs.any(|(sign, is_written)| *is_written == written && wanted.contains(sign))
    };
    let is_pattern = has(&['*', '?'], true);
    // `[` would be a set of signs for `ssh`. A name that has a star itself is not taken
    // for a pattern, and the two cannot be told from each other in one part.
    if has(&['['], true) || (is_pattern && has(&['*', '?'], false)) {
        return Err(Refused);
    }
    Ok(Part {
        text: signs.iter().map(|(sign, _)| sign).collect(),
        is_pattern,
    })
}

/// Windows takes both, and so does its `ssh` in an `Include`.
fn slash(sign: char) -> char {
    if sign == '\\' { '/' } else { sign }
}

fn slashes(path: &str) -> String {
    path.chars().map(slash).collect()
}

/// Also `C:`, without a slash.
fn is_absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    path.starts_with('/') || (bytes.get(1) == Some(&b':') && bytes[0].is_ascii_alphabetic())
}

/// Names that Windows takes for a device in every folder, also with an extension.
fn is_device(name: &str) -> bool {
    let name = name.split(['.', ':']).next().unwrap_or_default();
    let name = name.trim_end().to_ascii_uppercase();
    let is_port = |name: &str| {
        let number = name.strip_prefix("COM").or(name.strip_prefix("LPT"));
        number.is_some_and(|number| {
            let mut signs = number.chars();
            let is_number = |c: char| c.is_ascii_digit() || "¹²³".contains(c);
            signs.next().is_some_and(is_number) && signs.next().is_none()
        })
    };
    let others = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];
    others.contains(&&*name) || is_port(&name)
}

#[cfg(test)]
mod tests {
    #[test]
    fn devices_have_reserved_names() {
        for name in [
            "con", "NUL.txt", "Com1", "lpt9 .a", "aux:x", "COM²", "CONIN$",
        ] {
            assert!(super::is_device(name), "{name}");
        }
        for name in ["config", "com", "com10", "comx", "nul-1", "", "C:"] {
            assert!(!super::is_device(name), "{name}");
        }
    }
}
