//! The dialogs of the master password.

use super::saving::{ways_on, why_not_saved};
use super::{NO_MEMORY_FOR_KEY, WRONG_PASSWORD};
use crate::saver::{NotChanged, NotSaved};
use crate::settings::Kind;
use crate::visible::visible_text;

pub const MASTER_IS_ON: &str = "On: mRemoteX asks for it at each start, and all your data is \
    encrypted with it.";
pub const MASTER_IS_OFF: &str = "Off: Windows encrypts the saved passwords for your account. The \
    list of servers is not encrypted.";
pub const SET_MASTER: &str = "Set…";
pub const CHANGE_MASTER: &str = "Change…";
pub const REMOVE_MASTER: &str = "Remove…";

pub const LOSS_WARNING: &str = "If you forget it, the server list and all passwords are lost. \
    Nobody can restore them.";
pub const OLD_COPIES_STAY: &str = "Backup copies that were made before, by you or by another \
    program, stay as they are: without this password.";
pub const I_UNDERSTAND: &str = "I understand";
pub const GO_ON: &str = "Continue";
pub const DELETE_AND_GO_ON: &str = "Delete these files and continue";
pub const READABLE_FILES: &str = "These files can be read without the master password. They are \
    deleted when it is turned on:";
pub const OLDER_PASSWORD_FILES: &str = "These files are encrypted with the current master password \
    or an older one. They are deleted when the new one is set:";
/// After an update and before the first change the password of that time is the one of now.
pub const OLD_VAULTS: &str = "These files are copies of the server list and the passwords from \
    before an update. They open with the master password of that time. They are deleted when the \
    new one is set:";
pub const MOVE_THEM_FIRST: &str = "If you want to keep one of them, cancel and move it to \
    another folder first.";
pub const ENCRYPTED_BY_WINDOWS: &str = "These files stay. They are encrypted by your Windows \
    account, not by the master password:";
pub const FILES_HAVE_CHANGED: &str = "The master password was not changed: some files have \
    changed or cannot be read. Look at the list again.";

pub const CURRENT_PASSWORD: &str = "Current master password";
pub const NEW_PASSWORD: &str = "New master password";
pub const PASSWORD_AGAIN: &str = "New master password again";
pub const PASSWORD_RULE: &str = "At least 8 characters. A few words are easier to remember and \
    harder to guess.";
pub const TURNING_OFF: &str = "After this mRemoteX does not ask at the start. The list of \
    servers is not encrypted any more, and Windows encrypts the passwords for your account.";
pub const PASSWORDS_DIFFER: &str = "The two new passwords are not the same. Type them again.";
pub const CHANGING_MASTER: &str = "Encrypting…";
pub const MASTER_NOT_CHANGED_YET: &str = "The master password is still being changed. If you \
    close now, the next start can need the old one or the new one.";

pub fn master_title(kind: Kind) -> &'static str {
    match kind {
        Kind::TurnOn => "Set a master password",
        Kind::Change => "Change the master password",
        Kind::TurnOff => "Remove the master password",
    }
}

pub fn master_command(kind: Kind) -> &'static str {
    match kind {
        Kind::TurnOn => "Set password",
        Kind::Change => "Change password",
        Kind::TurnOff => "Remove password",
    }
}

pub fn master_changed(kind: Kind) -> &'static str {
    match kind {
        Kind::TurnOn => "The master password is set. mRemoteX asks for it at the next start.",
        Kind::Change => "The master password is changed.",
        Kind::TurnOff => "The master password is removed.",
    }
}

pub fn extra_files_unknown(error: &str) -> String {
    format!("The data folder cannot be read: {error}. Nothing was changed.")
}

/// In the dialog, which stays open.
pub fn not_changed(reason: &NotChanged) -> String {
    match reason {
        NotChanged::DocumentNotSaved(reason) => format!(
            "Nothing was changed, because your last changes could not be saved: {}.",
            why_not_saved(reason)
        ),
        NotChanged::TooShort => {
            "The new password is too short: it needs at least 8 characters.".to_owned()
        }
        NotChanged::WrongPassword => WRONG_PASSWORD.to_owned(),
        NotChanged::SamePassword => "The new password is the same as the current one.".to_owned(),
        NotChanged::SecretsUnreadable => "The saved passwords cannot be read here, so they \
            cannot be encrypted again. Start new saved passwords first."
            .to_owned(),
        NotChanged::NoMemory => NO_MEMORY_FOR_KEY.to_owned(),
        NotChanged::FilesLeft(_) => FILES_HAVE_CHANGED.to_owned(),
        NotChanged::Store(reason) => format!(
            "The master password was not changed: {}.",
            why_not_saved(reason)
        ),
    }
}

/// After an error. What the next unlock does depends on what is there by then.
pub fn still_open(names: &[String]) -> String {
    let names: Vec<_> = names.iter().map(|name| visible_text(name)).collect();
    format!(
        "Files without encryption by the master password are left from removing it: {}. After the \
         next unlock mRemoteX tries to delete them. If one of them or vault.mrx has changed by \
         then, it asks you instead.",
        names.join(", ")
    )
}

/// The red line in the window.
pub fn master_not_changed(reason: &NotSaved) -> String {
    let ways_on = ways_on(reason);
    match reason {
        NotSaved::RestartNeeded => format!(
            "The change of the master password was interrupted. The next start shows what counts: \
             it can ask for the old password, for the new one, or for none.{ways_on}"
        ),
        reason => format!(
            "The master password was not changed: {}.{ways_on}",
            why_not_saved(reason)
        ),
    }
}
