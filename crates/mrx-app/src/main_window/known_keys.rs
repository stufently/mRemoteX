//! The trusted keys of servers. Reading them can take long: the user's data may be
//! on a network drive.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::SharedString;
use mrx_ssh::HostKeyStore;
use tokio::runtime::Handle;

use crate::strings;

/// Nothing connects without the store.
pub(super) enum KnownKeys {
    Loading,
    Ready(Arc<HostKeyStore>),
    /// Why the program cannot connect to anything.
    Unusable(SharedString),
}

impl KnownKeys {
    /// Reads the file on a thread of the runtime, which the program does not wait
    /// for when it ends. The future itself runs anywhere.
    pub(super) async fn load(runtime: Handle, path: PathBuf) -> Self {
        let file = path.clone();
        let store = runtime.spawn_blocking(move || HostKeyStore::open(file));
        let reason = match store.await {
            Ok(Ok(store)) => return Self::Ready(Arc::new(store)),
            Ok(Err(error)) => strings::known_hosts_unusable(&error, &path),
            // Never the text of a panic: it may hold data.
            Err(_) => {
                let error = io::Error::other(strings::KNOWN_HOSTS_NOT_READ);
                strings::known_hosts_unusable(&error, &path)
            }
        };
        Self::Unusable(reason.into())
    }
}
