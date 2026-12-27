//! What takes time: reading a file and trying a password. Each on a thread of its own, so that a
//! disk that does not answer keeps neither the window nor the end of the program waiting.

use std::io;
use std::path::Path;
use std::sync::Arc;
use std::thread;

use mrx_core::OriginSource;
use mrx_import::{
    ConfCons, Contents, FileKey, OpenError, Protection, SshConfigError, read_ssh_config,
};
use secrecy::SecretString;
use tokio::sync::oneshot;

use super::computer::Computer;

/// Quotes nothing out of the file and does not name it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ReadError {
    NotFound,
    NotAFile,
    Unreadable,
    MremoteNg(OpenError),
    SshConfig(SshConfigError),
}

/// What is known about the passwords in a file of mRemoteNG.
pub struct Vault {
    pub file: Arc<ConfCons>,
    /// Somebody has set a password.
    pub is_protected: bool,
    /// Only until the passwords are read or the user does not want them.
    pub key: Option<Arc<FileKey>>,
}

pub enum Loaded {
    /// Not even the names can be read without a password.
    Locked(Arc<ConfCons>),
    Open(Contents, Option<Vault>),
}

pub enum Unlocked {
    Wrong,
    Failed(ReadError),
    /// With what is in the file, if that was wanted.
    Open(Arc<FileKey>, Option<Contents>),
}

/// An error of the receiver: the thread has died.
pub fn on_thread<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> oneshot::Receiver<T> {
    let (done, result) = oneshot::channel();
    // Without a thread the sender is dropped here.
    let _ = thread::Builder::new().name("import".into()).spawn(move || {
        let _ = done.send(work());
    });
    result
}

pub fn read(source: OriginSource, path: &Path, computer: Computer) -> Result<Loaded, ReadError> {
    match source {
        OriginSource::MremoteNg => read_mremoteng(&(computer.read)(path).map_err(of_system)?),
        OriginSource::SshConfig => read_ssh_config(path, &computer.machine())
            .map(|contents| Loaded::Open(contents, None))
            .map_err(ReadError::SshConfig),
    }
}

fn of_system(error: io::Error) -> ReadError {
    match error.kind() {
        io::ErrorKind::NotFound => ReadError::NotFound,
        io::ErrorKind::IsADirectory => ReadError::NotAFile,
        _ => ReadError::Unreadable,
    }
}

fn read_mremoteng(bytes: &[u8]) -> Result<Loaded, ReadError> {
    let file = Arc::new(ConfCons::open(bytes).map_err(ReadError::MremoteNg)?);
    let is_protected = file.protection() == Protection::Master;
    if file.is_fully_encrypted() && is_protected {
        return Ok(Loaded::Locked(file));
    }
    let key = match file.is_fully_encrypted() {
        true => file.key(None).ok().map(Arc::new),
        false => None,
    };
    let contents = file
        .contents(key.as_deref())
        .map_err(ReadError::MremoteNg)?;
    let vault = Vault {
        file,
        is_protected,
        key,
    };
    Ok(Loaded::Open(contents, Some(vault)))
}

pub fn unlock(file: &ConfCons, password: &SecretString, wants_contents: bool) -> Unlocked {
    let Ok(key) = file.key(Some(password)) else {
        return Unlocked::Wrong;
    };
    let contents = match wants_contents {
        true => file.contents(Some(&key)).map(Some),
        false => Ok(None),
    };
    match contents {
        Ok(contents) => Unlocked::Open(Arc::new(key), contents),
        Err(error) => Unlocked::Failed(ReadError::MremoteNg(error)),
    }
}
