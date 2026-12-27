//! What has become of a save, and what the store has to say about its files.

use std::error::Error;

use mrx_core::{SecretKind, Tree};
use mrx_store::{DataFile, Warning};

use super::master::still_open;
use crate::saver::NotSaved;
use crate::visible::{visible, visible_text};

pub const SAVING_BROKE: &str = "an internal error has stopped the saving of data, \
    start mRemoteX again";
pub const NOT_SAVED_IN_TIME: &str = "The disk does not answer, so mRemoteX could not save \
    its last changes. It closes without them.";

pub fn closed_unsaved(reason: &NotSaved) -> String {
    format!(
        "mRemoteX closes without your last changes: {}.",
        why_not_saved(reason)
    )
}

pub const RESTART: &str = "Restart";
pub const KEEP_MINE: &str = "Keep mine";
pub const NEW_SECRETS: &str = "Start new saved passwords";
pub const SAVING_BEFORE_CLOSE: &str = "Saving your changes before mRemoteX closes…";
pub const ANSWER_FIRST: &str = "Answer the question first, then close the window.";
pub const CLOSE_WITHOUT_SAVING: &str = "Close without saving";
pub const CLOSE_QUESTION: &str = "Close without your last changes?";
pub const NOT_SAVED_YET: &str =
    "The disk has not answered yet, so your last changes are not saved.";

/// For the middle of a sentence.
pub fn why_not_saved(reason: &NotSaved) -> String {
    match reason {
        NotSaved::Outside {
            file,
            only_copy: Some(copy),
        } => format!(
            "there is {copy}, but no {}. Another program has put it there or deleted the other",
            file.name()
        ),
        NotSaved::Outside { file, .. } => format!("another program has changed {}", file.name()),
        NotSaved::RestartNeeded => {
            "nothing can be saved until mRemoteX is started again".to_owned()
        }
        NotSaved::SecretsUnreadable => {
            "the saved passwords cannot be read here, so no new one can be added".to_owned()
        }
        NotSaved::Failed(reason) => reason.clone(),
    }
}

/// The red line while the last changes are only in memory.
pub fn not_saved(reason: &NotSaved) -> String {
    let why = why_not_saved(reason);
    format!("Changes are not saved: {why}.{}", ways_on(reason))
}

/// A new key is not trusted if it cannot be saved.
pub fn key_not_saved(reason: &NotSaved) -> String {
    let why = why_not_saved(reason);
    format!("A server key was not saved: {why}.{}", ways_on(reason))
}

pub fn no_new_secrets(reason: &NotSaved) -> String {
    let why = why_not_saved(reason);
    format!("The unreadable passwords are still in place: {why}.")
}

pub(super) fn ways_on(reason: &NotSaved) -> String {
    let restart = "Restart closes all tabs, loses what is not saved and reads the files again.";
    match reason {
        NotSaved::Outside {
            file: DataFile::KnownHosts,
            ..
        } => format!(
            " {restart} There is no other way: a server key that somebody has removed must not \
             come back."
        ),
        NotSaved::Outside { file, .. } => {
            let keys = match file {
                DataFile::Vault => ", and the former keys of servers with it",
                _ => "",
            };
            format!(
                " {restart} Keep mine puts your version back{keys}. The other version stays \
                 as a copy with .outside-… in its name."
            )
        }
        NotSaved::RestartNeeded => format!(" {restart}"),
        NotSaved::SecretsUnreadable | NotSaved::Failed(_) => String::new(),
    }
}

/// How many servers a warning names.
const NAMED: usize = 5;

/// One text for each thing to know. Passwords that are missing share one.
pub fn warnings<'a>(warnings: &'a [Warning], tree: &Tree) -> Vec<(String, Vec<&'a Warning>)> {
    let is_missing = |warning: &&Warning| matches!(warning, Warning::SecretMissing(..));
    let (missing, others): (Vec<_>, Vec<_>) = warnings.iter().partition(is_missing);
    let others = others.into_iter().map(|one| (warning(one), vec![one]));
    let missing = (!missing.is_empty()).then(|| (secrets_missing(&missing, tree), missing));
    others.chain(missing).collect()
}

pub fn warning(warning: &Warning) -> String {
    match warning {
        Warning::SecretsUnreadable => format!(
            "{SECRETS_UNREADABLE} mRemoteX asks for them instead and cannot save new ones. \
             “{NEW_SECRETS}” makes that possible again: the old ones stay as \
             secrets.mrx.unreadable-…, for the other computer or account."
        ),
        Warning::SecretMissing(..) => "A saved password is missing.".to_owned(),
        Warning::NotDeleted(name) => format!(
            "{} is left from an interrupted save and cannot be deleted. mRemoteX tries again \
             at the next start.",
            visible_text(name)
        ),
        Warning::OpenFileLeft(name) => format!(
            "{} can still be read without the master password, because it could not be \
             deleted. mRemoteX tries again at the next start. You can also delete it yourself.",
            visible_text(name)
        ),
        Warning::StillOpen(names) => still_open(names),
        Warning::OldPasswordLeft(name) => format!(
            "An older master password still opens {}. Delete this file if you do not need \
             it.",
            visible_text(name)
        ),
        Warning::LinkRemoved(name) => format!(
            "{} was a link to another place. mRemoteX has removed the link. What it pointed \
             to is still there and can have your data.",
            visible_text(name)
        ),
        Warning::SettingsDamaged => "settings.json is damaged, so the default settings count. The \
             next change keeps the damaged file as settings.json.damaged-… in the data folder."
            .to_owned(),
        Warning::SettingsNewer => "settings.json is from a newer version of mRemoteX. The default \
             settings count, and this version does not save any."
            .to_owned(),
        Warning::SettingsUnreadable(error) => {
            format!(
                "settings.json cannot be read, so the default settings count: {error}. mRemoteX \
                 does not save any until it is started again."
            )
        }
    }
}

const SECRETS_UNREADABLE: &str = "Windows cannot open the saved passwords. \
    This happens after a move to another computer or account.";

fn secrets_missing(missing: &[&Warning], tree: &Tree) -> String {
    let names = missing.iter().filter_map(|warning| {
        let Warning::SecretMissing(id, kind) = warning else {
            return None;
        };
        let name: String = tree.get(*id)?.name.chars().map(visible).collect();
        let kind = match kind {
            SecretKind::Password => "password",
            SecretKind::Passphrase => "passphrase",
        };
        Some(format!("“{name}” ({kind})"))
    });
    let mut names: Vec<_> = names.collect();
    let more = names.len().saturating_sub(NAMED);
    names.truncate(NAMED);
    let more = match more {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    format!(
        "These saved passwords are missing: {}{more}. mRemoteX asks for them.",
        names.join(", ")
    )
}

pub fn no_restart(error: &dyn Error) -> String {
    format!("mRemoteX has closed but could not start again. Start it yourself.\n\n{error}")
}
