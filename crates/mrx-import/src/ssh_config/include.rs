//! The files. Only regular ones are opened, none on the network, and not without an end:
//! the paths stand in a file that somebody else can have written.

use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::Path;

use super::expand::expand;
use super::{Machine, SshConfigError, glob};

/// Of all files together. One that is included twice counts twice.
const MAX_BYTES: usize = 1024 * 1024;
const MAX_FILES: usize = 1000;
/// Entries of folders, for all patterns together.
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
    pub(super) fn paths(&mut self, text: &str) -> Result<Vec<String>, Refused> {
        let home = self.machine.home.to_str().ok_or(Refused)?;
        let user = &self.machine.user;
        // The others depend on the server.
        let tokens = [('d', home), ('u', user.as_str())];
        let text = expand(text, &tokens, Some(self.machine)).ok_or(Refused)?;
        // It would be a set of signs for `ssh`.
        if text.contains('[') {
            return Err(Refused);
        }
        let (text, home) = (slashes(&text), slashes(home));
        let path = match text.strip_prefix('~') {
            Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("{home}{rest}"),
            Some(_) => return Err(Refused),
            None if is_absolute(&text) => text,
            None => format!("{home}/.ssh/{text}"),
        };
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
        let paths = glob::paths(&path, &mut self.entries);
        paths.map_err(|glob::TooMany| Refused)
    }

    /// None: there is no such file.
    pub(super) fn read(&mut self, path: &Path) -> Result<Option<Vec<u8>>, ReadError> {
        self.files = self.files.checked_sub(1).ok_or(ReadError::TooBig)?;
        // Before it is opened: that alone can wait for ever at a pipe.
        match fs::metadata(path) {
            Ok(data) if data.is_file() => {}
            Err(error) if is_missing(error.kind()) => return Ok(None),
            Ok(_) | Err(_) => return Err(ReadError::Refused),
        }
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

fn is_missing(kind: ErrorKind) -> bool {
    matches!(kind, ErrorKind::NotFound | ErrorKind::NotADirectory)
}

/// Windows takes both, and so does its `ssh` in an `Include`.
fn slashes(path: &str) -> String {
    path.replace('\\', "/")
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
