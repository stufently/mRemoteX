//! What the thread of the saver finds in the folder, and what a person can answer.

use std::path::Path;
use std::time::SystemTime;

use mrx_core::Document;
use mrx_store::{Keep, OpenError, Problem, ShownFile, Warning};
use secrecy::SecretString;

/// What is in the folder now, and why the last answer has not led further.
pub struct Step {
    pub found: Found,
    pub note: Option<String>,
}

/// Before `Open` no text here names a server.
pub enum Found {
    Open(Box<Open>),
    /// `wrong`: so was the password.
    Locked {
        wrong: bool,
    },
    /// The time is that of the previous copy, if it is good.
    DamagedVault {
        copy: Option<FileInfo>,
    },
    /// The password was right, but there are also open files.
    Conflict(Vec<FileInfo>),
    /// The open files that a new start deletes.
    StartOver(Vec<AskedFile>),
    Problem(Problem, FileInfo),
    Stopped(OpenError),
}

/// The data. The store stays on the thread.
pub struct Open {
    /// Why the answer before this has failed.
    pub note: Option<String>,
    pub document: Document,
    pub warnings: Vec<Warning>,
    pub master_password: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FileInfo {
    pub name: String,
    pub changed: Option<SystemTime>,
}

/// A file that goes if a person agrees: what they see, and what the answer counts for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AskedFile {
    pub info: FileInfo,
    pub shown: ShownFile,
}

impl FileInfo {
    pub(super) fn of(folder: &Path, name: String) -> Self {
        let data = std::fs::metadata(folder.join(&name));
        let changed = data.and_then(|data| data.modified()).ok();
        Self { name, changed }
    }
}

/// What a person has chosen.
pub enum Answer {
    Unlock(SecretString),
    /// To a `Conflict`. The thread still has the password.
    Keep(Keep),
    UsePreviousCopy,
    StartWithout,
    AskToStartOver,
    /// Deletes these files, if they are still as they were shown.
    StartOver(Vec<ShownFile>),
    /// Back from `StartOver`.
    Cancel,
    OpenAgain,
}

impl From<Found> for Step {
    fn from(found: Found) -> Self {
        Self { found, note: None }
    }
}

/// Nothing here names more than files.
impl Step {
    /// The thread has died, or never was there.
    pub fn broken(reason: &str) -> Self {
        let error = std::io::Error::other(reason.to_owned());
        Found::Stopped(OpenError::Folder(error)).into()
    }
}

impl Answer {
    /// The end of the program must not come in the middle of this.
    pub(super) fn writes(&self) -> bool {
        match self {
            Self::Keep(_) | Self::UsePreviousCopy | Self::StartWithout | Self::StartOver(_) => true,
            Self::Unlock(_) | Self::AskToStartOver | Self::Cancel | Self::OpenAgain => false,
        }
    }
}
