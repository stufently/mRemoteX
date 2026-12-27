//! The master password.

use mrx_core::Document;
use mrx_store::{
    Content, DataKey, Kdf, LockedStore, MasterError, Opened, ShownFile, Store, Sums, UnlockFailure,
    Warning, read_header, seal, unwrap_with_password, vault_from_json, wrap_with_password,
};

pub const MASTER: &str = "correct horse";

/// After a change.
pub const NEW: &str = "battery staple";

/// The files with these names, as a question would show them now.
pub fn shown(store: &Store, names: &[&str]) -> Vec<ShownFile> {
    let extra = store.extra_files().unwrap();
    let mut files = extra.readable;
    files.extend(extra.older_password);
    files.retain(|file| names.contains(&file.name()));
    assert_eq!(files.len(), names.len(), "{files:?}");
    files
}

pub fn names_of(files: &[ShownFile]) -> Vec<&str> {
    files.iter().map(ShownFile::name).collect()
}

pub fn change(store: &mut Store, delete: &[ShownFile]) -> Result<Vec<Warning>, MasterError> {
    store.change_master_password_with(&MASTER.into(), &NEW.into(), delete, Kdf::MIN)
}

pub fn opens(file: &[u8], password: &str) -> bool {
    let sealed = read_header(file);
    sealed.is_ok_and(|sealed| unwrap_with_password(sealed.slot(), &password.into()).is_ok())
}

pub fn conflict(opened: Opened) -> Box<LockedStore> {
    match locked(opened).unlock(&MASTER.into()) {
        Err((waiting, UnlockFailure::Conflict { .. })) => waiting,
        Err((_, failure)) => panic!("{failure:?}"),
        Ok(_) => panic!("nothing was asked"),
    }
}

pub fn turn_on(store: &mut Store, delete: &[ShownFile]) -> Result<Vec<Warning>, MasterError> {
    store.set_master_password_with(&MASTER.into(), delete, Kdf::MIN)
}

pub fn locked(opened: Opened) -> Box<LockedStore> {
    match opened {
        Opened::Locked(locked) => locked,
        Opened::Ready(..) => panic!("opened without a password"),
        Opened::Problem(recovery) => panic!("{:?}", recovery.problem()),
    }
}

pub fn unlock(opened: Opened) -> Result<(Box<Store>, Document, Vec<Warning>), UnlockFailure> {
    let unlocked = locked(opened).unlock(&MASTER.into());
    unlocked.map_err(|(_, failure)| failure)
}

/// What is in a vault with this password.
pub fn read_vault(file: &[u8]) -> (Document, Sums) {
    let sealed = read_header(file).unwrap();
    let key = unwrap_with_password(sealed.slot(), &MASTER.into()).unwrap();
    vault_from_json(&sealed.open(&key).unwrap()).unwrap()
}

/// A valid file with the password `MASTER`, whatever is in it.
pub fn vault_with(json: &[u8]) -> Vec<u8> {
    let key = DataKey::random().unwrap();
    let slot = wrap_with_password(&key, &MASTER.into(), Kdf::MIN).unwrap();
    seal(Content::Vault, &slot, &key, json).unwrap()
}

pub fn contains(content: &[u8], part: &[u8]) -> bool {
    content.windows(part.len()).any(|window| window == part)
}
