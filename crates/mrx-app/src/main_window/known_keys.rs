//! The trusted keys of servers. Reading them can take long: the user's data may be
//! on a network drive.

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::SharedString;
use mrx_ssh::HostKeyStore;

use crate::start::NoKeys;
use crate::strings;

/// Nothing connects without the store.
pub(super) enum KnownKeys {
    /// From this folder.
    Loading(PathBuf),
    Ready(Arc<HostKeyStore>),
    /// Why the program cannot connect to anything.
    Unusable(SharedString),
}

impl From<Result<Arc<HostKeyStore>, String>> for KnownKeys {
    fn from(keys: Result<Arc<HostKeyStore>, String>) -> Self {
        match keys {
            Ok(keys) => Self::Ready(keys),
            Err(reason) => Self::Unusable(reason.into()),
        }
    }
}

/// The window is there already, so it stays and says what is wrong.
impl From<Result<Arc<HostKeyStore>, NoKeys>> for KnownKeys {
    fn from(keys: Result<Arc<HostKeyStore>, NoKeys>) -> Self {
        Self::from(keys.map_err(|error| match error {
            NoKeys::InUse { .. } => strings::DATA_FOLDER_IN_USE.to_owned(),
            NoKeys::Unusable(reason) => reason,
        }))
    }
}
