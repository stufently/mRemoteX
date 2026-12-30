//! The JSON files. Each has its own version, which is read before anything else.

mod connections;
mod known_hosts;
mod secrets;
mod session;
mod upgrade;
mod vault;

use std::io::{self, Write};

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::container::read_header;
use crate::error::{FileError, Place};
pub use connections::{connections_from_json, connections_to_json};
pub use known_hosts::{known_hosts_from_json, known_hosts_to_json};
pub use secrets::{secrets_from_json, secrets_to_json};
pub use session::{session_from_json, session_to_json};
pub(crate) use upgrade::{
    is_old_version, is_unfinished_version, keep_old_version, old_versions, unfinished_versions,
};
pub(crate) use vault::older_vault;
pub use vault::{Sums, vault_from_json, vault_to_json};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum DataFile {
    Connections,
    Session,
    KnownHosts,
    Secrets,
    Vault,
}

impl DataFile {
    pub fn name(self) -> &'static str {
        match self {
            Self::Connections => "connections.json",
            Self::Session => "session.json",
            Self::KnownHosts => "known_hosts.json",
            Self::Secrets => "secrets.mrx",
            Self::Vault => "vault.mrx",
        }
    }

    /// The newest version that this program reads, and the one that it writes. For the two
    /// encrypted files it is the version of what is inside.
    pub(crate) fn version(self) -> u32 {
        match self {
            Self::Session => 3,
            Self::Connections => 2,
            Self::KnownHosts | Self::Secrets | Self::Vault => 1,
        }
    }

    /// False for a file that was cut while it was written. A file of a newer version
    /// counts as whole: this program cannot tell, and must not erase it.
    pub(crate) fn is_whole(self, bytes: &[u8]) -> bool {
        let read = match self {
            Self::Connections | Self::Session | Self::KnownHosts => {
                check_version(bytes, self.version()).map(|_| ())
            }
            Self::Secrets | Self::Vault => read_header(bytes).map(|_| ()),
        };
        !matches!(read, Err(FileError::Damaged(_)))
    }
}

/// All that is read of a text before its version is known.
#[derive(Deserialize)]
struct Versioned {
    version: u32,
}

fn check_version(json: &[u8], newest: u32) -> Result<u32, FileError> {
    let Versioned { version } = serde_json::from_slice(json).map_err(place)?;
    known(version, newest)
}

/// An older version has nothing that the newest one has not, so the same code reads both.
fn known(version: u32, newest: u32) -> Result<u32, FileError> {
    match version {
        0 => Err(FileError::Damaged(Place::Version)),
        _ if version > newest => Err(FileError::Newer { version }),
        _ => Ok(version),
    }
}

/// The version of a file that was read, if it is not the newest one.
pub(crate) fn older_version(file: DataFile, json: &[u8]) -> Option<u32> {
    let version = check_version(json, file.version()).ok()?;
    (version < file.version()).then_some(version)
}

/// `newest`: the newest version of this file that the program knows.
pub(crate) fn from_json<'a, T: Deserialize<'a>>(
    json: &'a [u8],
    newest: u32,
) -> Result<T, FileError> {
    check_version(json, newest)?;
    serde_json::from_slice(json).map_err(place)
}

/// Keeps only the place: the text of the error quotes values.
fn place(error: serde_json::Error) -> FileError {
    FileError::Damaged(Place::Json {
        line: error.line(),
        column: error.column(),
    })
}

/// The buffer has its full size from the start: one that grows leaves copies behind.
pub(crate) fn to_json(value: &impl Serialize) -> io::Result<Zeroizing<Vec<u8>>> {
    let mut size = Size(0);
    serde_json::to_writer_pretty(&mut size, value).map_err(|_| not_json())?;
    let mut json = Zeroizing::new(Vec::with_capacity(size.0));
    serde_json::to_writer_pretty(&mut *json, value).map_err(|_| not_json())?;
    Ok(json)
}

/// Of all that is saved, only the path of a key file can be such a text.
fn not_json() -> io::Error {
    let text = "a path with characters that are not Unicode cannot be saved";
    io::Error::new(io::ErrorKind::InvalidInput, text)
}

struct Size(usize);

impl Write for Size {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 += bytes.len();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
