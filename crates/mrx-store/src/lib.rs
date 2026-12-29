//! What the program keeps on the disk: the encrypted file, the JSON files and the way
//! they are written. This crate knows nothing about the network and the GUI. `open` gives
//! the `Store`, the way for the window to read and save.
//!
//! Keys and saved passwords have no `Debug`. An error names a place in a file, never
//! what is there.

mod container;
mod disk;
#[cfg(windows)]
mod dpapi;
mod error;
mod files;
mod leftovers;
mod lock;
mod master;
mod protect;
mod settings;
mod store;

pub use container::{
    Content, DataKey, Kdf, KeySlot, SealError, Sealed, UnlockError, read_header, seal,
    unwrap_with_password, wrap_with_password,
};
pub use disk::{
    Disk, Erased, FailingDisk, Fingerprint, Leftovers, MAX_FILE, RealDisk, copy_name, finish,
    new_name, replace,
};
#[cfg(windows)]
pub use dpapi::Dpapi;
pub use error::{FileError, Place};
pub use files::{
    DataFile, Sums, connections_from_json, connections_to_json, known_hosts_from_json,
    known_hosts_to_json, secrets_from_json, secrets_to_json, session_from_json, session_to_json,
    vault_from_json, vault_to_json,
};
pub use leftovers::{ExtraFiles, ShownFile};
pub use master::{Keep, MasterError, UnlockFailure, VaultDamage};
pub use protect::{KeyProtector, NoProtector, ProtectError};
pub use settings::{
    DoubleClick, Settings, SettingsError, ThemeChoice, WindowPlace, load_settings, save_settings,
};
pub use store::{
    LockedStore, OpenError, Opened, Part, Problem, Recovery, Store, StoreError, Warning, open,
    open_on,
};
