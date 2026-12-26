//! The data folder on the thread of the saver, whatever state it is in.

use std::mem::{self, Discriminant};
use std::path::PathBuf;

use mrx_store::{
    DataFile, Keep, LockedStore, OpenError, Opened, Part, Problem, Recovery, Store, UnlockFailure,
    copy_name,
};
use secrecy::SecretString;

use super::found::{Answer, FileInfo, Found, Open, Step};
use crate::strings;

type OpenFolder = Box<dyn FnMut() -> Result<Opened, OpenError> + Send>;

pub(super) enum Held {
    Nothing,
    /// The password is there while a `Conflict` waits for its answer.
    Locked(Box<LockedStore>, Option<SecretString>),
    Problem(Box<Recovery>),
    Ready(Box<Store>),
}

pub struct Folder {
    pub(super) path: PathBuf,
    open: OpenFolder,
    pub(super) held: Held,
    /// The parts whose last save has failed.
    pub(super) failed: Vec<Discriminant<Part>>,
}

impl Folder {
    /// `path` is only for the times of the files.
    pub fn new(
        path: PathBuf,
        open: impl FnMut() -> Result<Opened, OpenError> + Send + 'static,
    ) -> Self {
        Self {
            path,
            open: Box::new(open),
            held: Held::Nothing,
            failed: Vec::new(),
        }
    }

    pub(super) fn open(&mut self) -> Step {
        // First: it can have the lock.
        self.held = Held::Nothing;
        let opened = (self.open)();
        self.found(opened).into()
    }

    /// None: the data is open already, so this answer came twice.
    pub(super) fn answer(&mut self, answer: Answer) -> Option<Step> {
        Some(
            match (answer, mem::replace(&mut self.held, Held::Nothing)) {
                (_, Held::Ready(store)) => {
                    self.held = Held::Ready(store);
                    return None;
                }
                (Answer::Unlock(password), Held::Locked(store, _)) => match store.unlock(&password)
                {
                    Ok((store, document, warnings)) => self
                        .found(Ok(Opened::Ready(store, document, warnings)))
                        .into(),
                    Err((store, failure)) => self.refused(store, password, failure),
                },
                (Answer::Keep(keep), Held::Locked(store, Some(password))) => {
                    match store.resolve(&password, keep) {
                        Ok(opened) => self.found(Ok(opened)).into(),
                        // The vault can be put away already. Only the start can tell.
                        Err((store, failure @ UnlockFailure::Io(..)))
                            if keep == Keep::OpenFiles =>
                        {
                            drop(store);
                            self.open_after(strings::answer_failed(&failure))
                        }
                        Err((store, failure)) => self.refused(store, password, failure),
                    }
                }
                (Answer::UsePreviousCopy, Held::Locked(store, _)) => {
                    self.found_or_again(store.use_previous_copy())
                }
                (Answer::UsePreviousCopy, Held::Problem(recovery)) => {
                    self.found_or_again(recovery.use_previous_copy())
                }
                (Answer::StartWithout, Held::Problem(recovery)) => {
                    self.found_or_again(recovery.set_aside())
                }
                (Answer::AskToStartOver, Held::Locked(store, _)) => {
                    self.ask_to_start_over(store, None)
                }
                (Answer::StartOver(delete), Held::Locked(store, _)) => {
                    match store.start_over(&delete) {
                        Ok(opened) => self.found(Ok(opened)).into(),
                        Err((store, error)) => {
                            let note = strings::not_started_over(&error);
                            self.ask_to_start_over(store, Some(note))
                        }
                    }
                }
                (Answer::Cancel, Held::Locked(store, _)) => self.locked(store, false).into(),
                // Also an answer to a question that is not there any more.
                (_, held) => {
                    // It has the lock.
                    drop(held);
                    self.open()
                }
            },
        )
    }

    fn found(&mut self, opened: Result<Opened, OpenError>) -> Found {
        match opened {
            Ok(Opened::Ready(store, document, warnings)) => {
                let master_password = store.has_master_password();
                self.held = Held::Ready(store);
                Found::Open(Box::new(Open {
                    note: None,
                    document,
                    warnings,
                    master_password,
                }))
            }
            Ok(Opened::Locked(store)) => self.locked(store, false),
            Ok(Opened::Problem(recovery)) => {
                let problem = *recovery.problem();
                let (Problem::Damaged { file, .. } | Problem::Missing { file }) = problem;
                self.held = Held::Problem(recovery);
                Found::Problem(problem, self.info(copy_name(file.name())))
            }
            Err(error) => Found::Stopped(error),
        }
    }

    /// An error of an answer has given the lock back.
    fn found_or_again(&mut self, opened: Result<Opened, OpenError>) -> Step {
        match opened {
            Err(error) => self.open_after(strings::answer_failed(&error)),
            opened => self.found(opened).into(),
        }
    }

    fn open_after(&mut self, note: String) -> Step {
        let step = self.open();
        Step {
            note: Some(note),
            ..step
        }
    }

    pub(super) fn locked(&mut self, store: Box<LockedStore>, wrong: bool) -> Found {
        let damage = store.damage();
        self.held = Held::Locked(store, None);
        match damage {
            None => Found::Locked { wrong },
            Some(damage) => Found::DamagedVault {
                copy: damage
                    .previous_copy
                    .then(|| self.info(copy_name(DataFile::Vault.name()))),
            },
        }
    }

    fn refused(
        &mut self,
        store: Box<LockedStore>,
        password: SecretString,
        failure: UnlockFailure,
    ) -> Step {
        let note = match failure {
            UnlockFailure::WrongPassword => return self.locked(store, true).into(),
            UnlockFailure::Damaged(_) => return self.locked(store, false).into(),
            UnlockFailure::Newer { file, version } => {
                return Found::Stopped(OpenError::Newer { file, version }).into();
            }
            UnlockFailure::Conflict { files } => {
                self.held = Held::Locked(store, Some(password));
                return Found::Conflict(self.infos(files)).into();
            }
            UnlockFailure::NoMemory => strings::NO_MEMORY_FOR_KEY.to_owned(),
            UnlockFailure::Io(file, error) => strings::file_failed(file, &error),
        };
        Step {
            found: self.locked(store, false),
            note: Some(note),
        }
    }

    pub(super) fn infos(&self, names: Vec<String>) -> Vec<FileInfo> {
        names.into_iter().map(|name| self.info(name)).collect()
    }

    fn info(&self, name: String) -> FileInfo {
        FileInfo::of(&self.path, name)
    }
}
