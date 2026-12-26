//! The data folder at the start of the program.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use mrx_ssh::HostKeyStore;
use mrx_store::{DataFile, KeyProtector, OpenError, Opened};
use tokio::runtime::Runtime;
use tokio::time::timeout;

use crate::instance::second_copy;
use crate::saver::{self, NotReady, Saver, SaverEnd};
use crate::strings;

/// The window waits so long for the data. A disk that needs more time must not look like a
/// program that does not start.
const OPEN_LIMIT: Duration = Duration::from_secs(5);

/// What the window starts with. The text says why nothing can connect.
pub enum Data {
    Opened(Result<Arc<HostKeyStore>, String>),
    Opening(Opening),
}

#[derive(Debug)]
pub enum NoKeys {
    InUse { pid: Option<u32> },
    Unusable(String),
}

/// The folder while the thread of the saver reads it.
pub struct Opening {
    pub folder: PathBuf,
    saver: Saver,
    opened: saver::Opening,
}

impl Opening {
    pub fn new(
        folder: PathBuf,
        open: impl FnOnce() -> Result<Opened, OpenError> + Send + 'static,
    ) -> std::io::Result<(Self, SaverEnd)> {
        let (saver, opened, end) = Saver::start(open)?;
        let opening = Self {
            folder,
            saver,
            opened,
        };
        Ok((opening, end))
    }

    /// Only the host key store may save known hosts. Can be dropped and called again until
    /// it has given a result. Needs no runtime.
    pub async fn keys(&mut self) -> Result<Arc<HostKeyStore>, NoKeys> {
        let document = match (&mut self.opened).await {
            Ok(Ok(document)) => document,
            Ok(Err(NotReady::Error(OpenError::InUse { pid }))) => {
                return Err(NoKeys::InUse { pid });
            }
            Ok(Err(reason)) => {
                let text = strings::data_unusable(&reason, &self.folder);
                return Err(NoKeys::Unusable(text));
            }
            Err(_) => return Err(NoKeys::Unusable(strings::opening_broke(&self.folder))),
        };
        let file = Arc::new(self.saver.clone());
        let keys = HostKeyStore::new(document.known_hosts, file).map_err(|error| {
            let path = self.folder.join(DataFile::KnownHosts.name());
            NoKeys::Unusable(strings::known_hosts_unusable(&error, &path))
        })?;
        Ok(Arc::new(keys))
    }
}

/// Opens the folder. An error is the exit code: another copy of the program has it, and that
/// one was shown.
pub fn open(
    runtime: &Runtime,
    folder: Option<PathBuf>,
    show_error: impl FnOnce(&str),
) -> Result<(Data, Option<SaverEnd>), i32> {
    let Some(folder) = folder else {
        return Ok((Data::Opened(Err(strings::NO_DATA_DIR.into())), None));
    };
    let path = folder.clone();
    match Opening::new(folder, move || mrx_store::open(&path, protector())) {
        Ok((opening, end)) => {
            let data = wait(runtime, opening, OPEN_LIMIT, show_error)?;
            Ok((data, Some(end)))
        }
        Err(error) => Ok((Data::Opened(Err(strings::no_saver(error))), None)),
    }
}

fn wait(
    runtime: &Runtime,
    mut opening: Opening,
    limit: Duration,
    show_error: impl FnOnce(&str),
) -> Result<Data, i32> {
    let keys = runtime.block_on(async { timeout(limit, opening.keys()).await });
    match keys {
        Ok(Ok(keys)) => Ok(Data::Opened(Ok(keys))),
        Ok(Err(NoKeys::Unusable(reason))) => Ok(Data::Opened(Err(reason))),
        Ok(Err(NoKeys::InUse { pid })) => Err(second_copy(pid, show_error)),
        Err(_) => Ok(Data::Opening(opening)),
    }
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
