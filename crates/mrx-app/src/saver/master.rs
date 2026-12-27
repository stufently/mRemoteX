//! The master password: turning it on, changing it and turning it off. The keys take seconds.

use std::mem::discriminant;
use std::sync::atomic::Ordering;

use mrx_store::{ExtraFiles, Kdf, MasterError, Part, ShownFile, Store, Warning};
use secrecy::SecretString;
use tokio::sync::{mpsc, oneshot};

use super::folder::Folder;
use super::{AskedFile, FileInfo, Job, News, NotSaved, Saver};
use crate::visible::visible_text;

/// `delete`: the files that a person agreed to delete, as they were shown.
pub enum MasterChange {
    TurnOn {
        new: SecretString,
        delete: Vec<ShownFile>,
    },
    Change {
        old: SecretString,
        new: SecretString,
        delete: Vec<ShownFile>,
    },
    TurnOff {
        old: SecretString,
    },
}

/// What has become of it.
pub struct Changed {
    /// Whether there is a master password now.
    pub is_on: bool,
    pub result: Result<Vec<Warning>, NotChanged>,
    /// Open files that turning off has written and could not take back after an error.
    pub still_open: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum NotChanged {
    /// The last changes of the document could not be saved, so nothing was begun.
    DocumentNotSaved(NotSaved),
    TooShort,
    WrongPassword,
    SamePassword,
    SecretsUnreadable,
    NoMemory,
    /// Nobody has agreed to delete some of these files.
    FilesLeft(ExtraInfo),
    /// After `RestartNeeded` the next start can find the new state.
    Store(NotSaved),
}

/// Files that a change of the master password does not take along.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ExtraInfo {
    pub readable: Vec<AskedFile>,
    /// By the Windows account.
    pub encrypted: Vec<FileInfo>,
    pub older_password: Vec<AskedFile>,
    /// Those of them from before an upgrade.
    pub older_version: Vec<AskedFile>,
}

impl Saver {
    /// What to show before a change. An error: the folder cannot be read.
    pub fn extra_files(&self) -> oneshot::Receiver<Result<ExtraInfo, String>> {
        self.send(Job::ExtraFiles)
    }

    /// Changes the master password after all saves that were sent before. If the last save of
    /// one of these parts has failed, it is saved first, and after another error nothing begins.
    pub fn change_master(
        &self,
        first: Vec<Part>,
        change: MasterChange,
    ) -> oneshot::Receiver<Changed> {
        self.flags.used.store(true, Ordering::SeqCst);
        self.send(|answer| Job::Master(first, change, answer))
    }
}

impl Folder {
    /// None: there is no store.
    pub(super) fn extra_files(&mut self) -> Option<Result<ExtraInfo, String>> {
        let extra = self.store()?.extra_files();
        Some(match extra {
            Ok(extra) => Ok(self.extra_info(extra)),
            Err(error) => Err(error.to_string()),
        })
    }

    pub(super) fn change_master(
        &mut self,
        first: Vec<Part>,
        change: MasterChange,
        news: &mpsc::UnboundedSender<News>,
    ) -> Option<Changed> {
        let mut still_open = Vec::new();
        let result = self.save_and_change(first, change, news, &mut still_open)?;
        let is_on = self.store()?.has_master_password();
        Some(Changed {
            is_on,
            result,
            still_open,
        })
    }

    fn save_and_change(
        &mut self,
        first: Vec<Part>,
        change: MasterChange,
        news: &mpsc::UnboundedSender<News>,
        still_open: &mut Vec<String>,
    ) -> Option<Result<Vec<Warning>, NotChanged>> {
        // Saving again what is saved would lose the previous copy.
        let unsaved = |part: &Part| self.failed.contains(&discriminant(part));
        let first: Vec<_> = first.into_iter().filter(unsaved).collect();
        for part in first {
            let is_session = matches!(part, Part::Session(_));
            match self.save(part)? {
                Ok(warnings) if warnings.is_empty() => {}
                Ok(warnings) => {
                    let _ = news.send(News::Warnings(warnings));
                }
                // Nobody loses data without the open tabs.
                Err(_) if is_session => {}
                Err(reason) => return Some(Err(NotChanged::DocumentNotSaved(reason))),
            }
        }
        let changed = carry_out(self.store()?, &change).map_err(|error| match error {
            MasterError::StillOpen { reason, files } => {
                *still_open = files;
                *reason
            }
            error => error,
        });
        Some(changed.map_err(|error| self.not_changed(error)))
    }

    fn not_changed(&mut self, error: MasterError) -> NotChanged {
        match error {
            MasterError::TooShort => NotChanged::TooShort,
            MasterError::WrongPassword => NotChanged::WrongPassword,
            MasterError::SamePassword => NotChanged::SamePassword,
            MasterError::SecretsUnreadable => NotChanged::SecretsUnreadable,
            MasterError::NoMemory => NotChanged::NoMemory,
            // The error has only those that are new. The question is about all.
            MasterError::FilesLeft(names) => match self.extra_files() {
                Some(Ok(extra)) => NotChanged::FilesLeft(extra),
                _ => {
                    let error = MasterError::FilesLeft(names).to_string();
                    NotChanged::Store(NotSaved::Failed(visible_text(&error)))
                }
            },
            MasterError::Store(error) => NotChanged::Store(self.not_saved(error)),
            // `save_and_change` has taken the files out.
            MasterError::StillOpen { reason, .. } => self.not_changed(*reason),
        }
    }

    fn extra_info(&self, extra: ExtraFiles) -> ExtraInfo {
        ExtraInfo {
            readable: self.asked(extra.readable),
            encrypted: self.infos(extra.encrypted),
            older_password: self.asked(extra.older_password),
            older_version: self.asked(extra.older_version),
        }
    }
}

/// For the people who use the program. Its tests check the numbers.
pub(super) const RELEASE_KDF: Kdf = Kdf::DEFAULT;
/// The tests make many keys.
const KDF: Kdf = if cfg!(test) { Kdf::MIN } else { RELEASE_KDF };
// No test sees the `KDF` of the program, so a program with another one does not compile.
const _: () = assert!(
    cfg!(test)
        || KDF.m_kib == RELEASE_KDF.m_kib && KDF.t == RELEASE_KDF.t && KDF.p == RELEASE_KDF.p
);

fn carry_out(store: &mut Store, change: &MasterChange) -> Result<Vec<Warning>, MasterError> {
    match change {
        MasterChange::TurnOn { new, delete } => store.set_master_password_with(new, delete, KDF),
        MasterChange::Change { old, new, delete } => {
            store.change_master_password_with(old, new, delete, KDF)
        }
        MasterChange::TurnOff { old } => store.remove_master_password(old),
    }
}
