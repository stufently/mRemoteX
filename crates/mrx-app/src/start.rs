//! The data folder at the start of the program.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::App;
use mrx_store::{KeyProtector, OpenError};
use tokio::runtime::Runtime;
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;

use crate::alerts::{NoSystem, System};
use crate::instance::{second_copy, show_running_copy};
use crate::saver::{Folder, Found, Loaded, News, Saver, SaverEnd, Started, Step};
use crate::{local_shells, settings, strings};

/// The window waits so long for the data. A disk that needs more time must not look like a
/// program that does not start.
const OPEN_LIMIT: Duration = Duration::from_secs(5);

/// What the window starts with.
pub struct Start {
    /// For the text while it is read.
    pub folder: PathBuf,
    pub first: First,
    /// None: nothing can be opened or saved.
    pub saver: Option<(Saver, mpsc::UnboundedReceiver<News>)>,
    /// Shows the copy of the program that uses the folder. Can take seconds.
    pub show_copy: fn(u32) -> bool,
    /// Read before the data. None: somebody has taken them.
    settings: Option<oneshot::Receiver<Loaded>>,
    /// The buttons for testers.
    pub load_test: bool,
    pub find_shells: local_shells::Find,
    /// For the alerts about agents.
    pub system: Rc<dyn System>,
}

/// What is in the folder.
pub enum First {
    Known(Step),
    /// The thread of the saver still reads it.
    Reading(oneshot::Receiver<Step>),
}

impl Start {
    fn broken(folder: PathBuf, reason: &str) -> Self {
        Self {
            folder,
            first: First::Known(Step::broken(reason)),
            saver: None,
            show_copy: show_running_copy,
            settings: None,
            load_test: false,
            find_shells: Rc::new(local_shells::search),
            system: Rc::new(NoSystem),
        }
    }

    pub fn new(path: PathBuf, folder: Folder) -> std::io::Result<(Self, SaverEnd)> {
        let Started {
            saver,
            first,
            settings,
            news,
            end,
        } = Saver::start(folder)?;
        let start = Self {
            folder: path,
            first: First::Reading(first),
            saver: Some((saver, news)),
            show_copy: show_running_copy,
            settings: Some(settings),
            load_test: false,
            find_shells: Rc::new(local_shells::search),
            system: Rc::new(NoSystem),
        };
        Ok((start, end))
    }

    /// The settings count from here on. The first window needs them for its place.
    pub fn begin_settings(&mut self, cx: &mut App) {
        if let Some(read) = self.settings.take() {
            let saver = self.saver.as_ref().map(|(saver, _)| saver.clone());
            settings::begin(read, saver, cx);
        }
    }
}

/// Opens the folder. An error is the exit code: another copy of the program has it, and that
/// one was shown.
pub fn open(
    runtime: &Runtime,
    folder: Option<PathBuf>,
    show_error: impl FnOnce(&str),
) -> Result<(Start, Option<SaverEnd>), i32> {
    let Some(path) = folder else {
        return Ok((Start::broken(PathBuf::new(), strings::NO_APPDATA), None));
    };
    let dir = path.clone();
    let folder = Folder::new(path.clone(), move || mrx_store::open(&dir, protector()));
    match Start::new(path.clone(), folder) {
        Ok((start, end)) => {
            let start = wait(runtime, start, OPEN_LIMIT, show_error)?;
            Ok((start, Some(end)))
        }
        Err(error) => Ok((Start::broken(path, &strings::no_saver(error)), None)),
    }
}

fn wait(
    runtime: &Runtime,
    mut start: Start,
    limit: Duration,
    show_error: impl FnOnce(&str),
) -> Result<Start, i32> {
    if let First::Reading(first) = &mut start.first
        && let Ok(step) = runtime.block_on(async { timeout(limit, first).await })
    {
        let step = step.unwrap_or_else(|_| Step::broken(strings::OPENING_BROKE));
        if let Found::Stopped(OpenError::InUse { pid }) = step.found {
            return Err(second_copy(pid, show_error));
        }
        start.first = First::Known(step);
    }
    Ok(start)
}

#[cfg(windows)]
fn protector() -> Arc<dyn KeyProtector> {
    Arc::new(mrx_store::Dpapi)
}

#[cfg(not(windows))]
fn protector() -> Arc<dyn KeyProtector> {
    Arc::new(mrx_store::NoProtector)
}

#[cfg(test)]
mod tests;
