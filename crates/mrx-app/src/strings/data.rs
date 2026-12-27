//! The data folder, before the data is open. Nothing here names a server.

use std::fmt::Display;
use std::io;
use std::path::Path;

use mrx_store::{DataFile, MasterError, OpenError, Problem, copy_name};

use crate::saver::{AskedFile, FileInfo};
use crate::system::local_time;
use crate::visible::visible_text;

pub const NO_APPDATA: &str = "the variable APPDATA does not name a folder";
pub const OPENING_BROKE: &str = "an internal error stopped the reading, start mRemoteX again";
pub const DATA_FOLDER_IN_USE: &str = "This data folder is in use by another copy of mRemoteX";
pub const CANNOT_OPEN: &str = "mRemoteX cannot open its data";
pub const TRY_AGAIN: &str = "Try again";

pub fn opening_data(folder: &Path) -> String {
    format!("Reading your data…\nFolder: {}", folder.display())
}

pub fn no_saver(error: impl Display) -> String {
    format!("mRemoteX could not start to read it: {error}")
}

pub fn stopped(error: &OpenError) -> String {
    match error {
        OpenError::InUse { .. } => format!("{DATA_FOLDER_IN_USE}."),
        OpenError::Newer { .. } => format!(
            "{}. Use that version. This one has changed nothing.",
            capital(error)
        ),
        _ => format!("{}. Nothing was changed.", capital(error)),
    }
}

fn capital(text: impl Display) -> String {
    let text = text.to_string();
    let mut chars = text.chars();
    // Not the name of a file.
    match chars.next() {
        Some(first) if !text.contains(".json") && !text.contains(".mrx") => {
            first.to_uppercase().chain(chars).collect()
        }
        _ => text,
    }
}

pub const LOCKED: &str = "Your data is encrypted";
pub const MASTER_PASSWORD: &str = "Master password";
pub const UNLOCK: &str = "Unlock";
pub const UNLOCKING: &str = "Checking…";
pub const WRONG_PASSWORD: &str = "The master password is wrong.";
pub const FORGOT_PASSWORD: &str = "Forgot the password?";
pub const NO_MEMORY_FOR_KEY: &str = "There is not enough free memory to check the password: \
    it needs 128 MB. Close other programs and try again.";

/// Trying again can help.
pub fn file_failed(file: DataFile, error: &io::Error) -> String {
    format!(
        "{} cannot be used: {error}. Another program may be using it, try again.",
        file.name()
    )
}

pub fn answer_failed(error: &impl Display) -> String {
    format!("That did not work: {error}. The folder was read again.")
}

pub fn folder_not_read(error: &io::Error) -> String {
    format!("The data folder cannot be read: {error}. Try again.")
}

pub const FILE_DAMAGED: &str = "A data file is damaged";
pub const FILE_MISSING: &str = "A data file is missing";
pub const USE_PREVIOUS_COPY: &str = "Use the previous copy";
pub const START_WITHOUT: &str = "Start without it";

/// The name can come from anybody. The answer has the real one.
pub fn file_line(file: &FileInfo) -> String {
    let changed = file.changed.map(local_time);
    let changed = changed.unwrap_or_else(|| "unknown".to_owned());
    format!("{}, changed: {changed}", visible_text(&file.name))
}

/// In a question about deleting it.
pub fn asked_line(file: &AskedFile) -> String {
    match file.shown.is_readable() {
        true => file_line(&file.info),
        false => format!("{}, {CANNOT_BE_READ}", visible_text(&file.info.name)),
    }
}

/// In the place of the time. There is no answer that would help.
pub const CANNOT_BE_READ: &str = "cannot be read, so mRemoteX does not delete it. Move it to \
    another folder or delete it yourself, then open this question again.";

pub fn problem(problem: Problem) -> String {
    let no_choice = "mRemoteX does not choose for you, and nothing was changed.";
    match problem {
        Problem::Missing { file } => format!(
            "{} is missing, but its previous copy is there. {no_choice}",
            file.name()
        ),
        Problem::Damaged {
            file,
            previous_copy: true,
        } => format!(
            "{} cannot be read. There is a good previous copy. {no_choice}",
            file.name()
        ),
        Problem::Damaged { file, .. } => format!(
            "{} cannot be read, and there is no good previous copy ({}). {no_choice}",
            file.name(),
            copy_name(file.name())
        ),
    }
}

/// What "Start without it" means.
pub fn without(file: DataFile) -> &'static str {
    match file {
        DataFile::Connections => {
            "Without it the list of servers is empty, and the next saves forget the passwords \
             that belong to it. The file is kept under another name."
        }
        DataFile::KnownHosts => {
            "Without it all servers are unknown: mRemoteX asks about the key of each one again \
             and cannot see that a key has changed. The file is kept under another name."
        }
        DataFile::Session => {
            "Without it the tabs of the last time do not come back. The file is kept under \
             another name."
        }
        DataFile::Secrets | DataFile::Vault => {
            "Without it mRemoteX asks for all passwords again. The file is kept under another \
             name."
        }
    }
}

pub fn vault_damaged(has_copy: bool) -> String {
    let copy = match has_copy {
        true => "There is a good previous copy. It can have older changes and an older password.",
        false => "There is no good previous copy.",
    };
    format!("vault.mrx, your encrypted data, is damaged or missing. {copy}")
}

pub const START_OVER_IS_POSSIBLE: &str =
    "You can start over with empty data. mRemoteX asks once more before it does that.";

pub const CONFLICT: &str = "Which data is the right one?";
pub const CONFLICT_TEXT: &str = "The password is right. But next to the encrypted data there are \
    files without encryption that do not belong to it. A synchronization may have brought back \
    one or the other. Nothing was changed.";
pub const USE_OPEN_FILES: &str = "Use the open files";
pub const USE_OPEN_FILES_ADVICE: &str = "Use the open files: there is no master password any \
    more. The encrypted data is kept as vault.mrx.outside-….";
pub const USE_VAULT: &str = "Use the encrypted data";
pub const USE_VAULT_ADVICE: &str = "Use the encrypted data: the open files are kept with \
    .outside-… in their names. Everybody can read those without the password.";

pub const START_OVER: &str = "Start over…";
pub const START_OVER_TITLE: &str = "Start over without your data?";
pub const DELETE_THEM: &str = "Delete them and start over";
pub const OPEN_FILES_CAN_BE_NEWER: &str = "They can be newer than the encrypted data. If you \
    want to keep them, cancel and move them to another folder first.";
pub const START_OVER_ADVICE: &str = "Nobody can restore a forgotten password. The encrypted data \
    is kept as vault.mrx.locked-…, in case you remember it. The list of servers, the passwords \
    and the keys of servers are empty after this. Unfinished files \
    that an interrupted save has left (….new) are removed.";

pub fn start_over(nothing_open: bool) -> &'static str {
    match nothing_open {
        true => "There are no open files with data next to the encrypted data.",
        false => "These files next to the encrypted data are deleted:",
    }
}

pub fn not_started_over(error: &MasterError) -> String {
    match error {
        MasterError::FilesLeft(_) => {
            "Nothing was started over: these files have changed since the list was shown or \
             cannot be read. Look at them again."
                .to_owned()
        }
        error => format!("That did not work: {error}."),
    }
}
