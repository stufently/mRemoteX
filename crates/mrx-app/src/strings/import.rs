//! The window for importing from another program. What was found is in `import_report.rs`.

use mrx_core::{CommandError, OriginSource};
use mrx_import::{OpenError, SshConfigError};

use super::{command_failed, why_not_saved};
use crate::import::ReadError;
use crate::saver::NotSaved;

pub const IMPORT_FROM_MREMOTENG: &str = "Import from mRemoteNG…";
pub const IMPORT_FROM_SSH_CONFIG: &str = "Import from SSH config…";
pub const IMPORT: &str = "Import";
pub const IMPORT_FILE: &str = "File";
pub const PRESS_ENTER_TO_READ: &str = "Press Enter to read the file.";
pub const READING_FILE: &str = "Reading the file…";
pub const CHECKING_PASSWORD: &str = "Checking the password…";
pub const STOP: &str = "Stop";
pub const STOPPING: &str = "Stopping…";
pub const IMPORTING: &str = "Saving…";
pub const IMPORT_PASSWORDS: &str = "Also import saved passwords";
pub const IMPORT_COMMANDS: &str = "Also import commands that run after login";
pub const KNOWN_COMMANDS_STAY: &str = "\
    An import does not add or change the commands of servers and folders that are already here.";
pub const COMMANDS_IN_FILE: &str = "Commands in the file";
pub const MREMOTENG_PASSWORD: &str = "mRemoteNG password";
pub const MREMOTENG_PASSWORD_TEXT: &str =
    "The file has a password. mRemoteX forgets it as soon as the saved passwords are read.";
pub const FILE_IS_ENCRYPTED: &str = "\
    The whole file is encrypted. Enter its password to see what is in it. mRemoteX forgets it \
    after reading the saved passwords, or when this window closes.";
pub const WRONG_MREMOTENG_PASSWORD: &str = "This is not the password of the file. Try again.";
pub const EVERYTHING_IS_HERE: &str = "Everything is already here.";
pub const NOTHING_IN_FILE: &str = "This file has no servers that can be imported.";
pub const TREE_HAS_CHANGED: &str =
    "Nothing was imported yet: the tree has changed meanwhile. These are the new numbers.";
pub const IMPORT_BROKE: &str = "Nothing was imported: an internal error has stopped the work.";

pub fn import_title(source: OriginSource) -> &'static str {
    match source {
        OriginSource::MremoteNg => "Import from mRemoteNG",
        OriginSource::SshConfig => "Import from SSH config",
    }
}

pub fn choose_import_file(source: OriginSource) -> &'static str {
    match source {
        OriginSource::MremoteNg => "Choose the file of mRemoteNG, usually confCons.xml.",
        OriginSource::SshConfig => "Choose the config file of OpenSSH.",
    }
}

pub fn reading_passwords(done: usize, all: usize) -> String {
    format!("Reading passwords: {done} of {all}")
}

/// Quotes nothing out of the file and does not name it: the field above does.
pub fn read_error(error: ReadError) -> String {
    match error {
        ReadError::NotFound => "There is no such file.".to_owned(),
        ReadError::NotAFile => "This is not a file.".to_owned(),
        ReadError::Unreadable => "The file cannot be read.".to_owned(),
        ReadError::MremoteNg(OpenError::EncryptedOtherwise) => {
            "The whole file is encrypted in a way that mRemoteX does not support, so nothing in \
             it can be imported."
                .to_owned()
        }
        ReadError::MremoteNg(error) => format!("Nothing can be imported: {error}."),
        ReadError::SshConfig(SshConfigError::Unreadable) => {
            "The file is not there or cannot be read.".to_owned()
        }
        ReadError::SshConfig(error) => format!("Nothing can be imported: {error}."),
    }
}

pub fn import_refused(error: &CommandError) -> String {
    match error {
        CommandError::BadImport => {
            "Nothing can be imported: the connections in this file contradict each other."
                .to_owned()
        }
        error => format!("Nothing can be imported. {}", command_failed(error)),
    }
}

/// The tree is as it was before.
pub fn import_not_saved(reason: &NotSaved) -> String {
    let why = why_not_saved(reason);
    format!("Nothing was imported, because it cannot be saved: {why}.")
}

/// The tree has changed again since, so the import stays in it.
pub fn import_only_in_memory(reason: &NotSaved) -> String {
    let why = why_not_saved(reason);
    format!("Imported, but not saved yet: {why}.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_that_the_tree_refuses_is_explained() {
        for error in [CommandError::BadImport, CommandError::BadPassword] {
            let text = import_refused(&error);
            assert!(text.starts_with("Nothing can be imported"), "{text}");
        }
    }
}
