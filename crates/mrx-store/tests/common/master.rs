//! The master password.

use mrx_core::Document;
use mrx_store::{
    Content, DataKey, Kdf, LockedStore, MasterError, Opened, Store, Sums, UnlockFailure, Warning,
    read_header, seal, unwrap_with_password, vault_from_json, wrap_with_password,
};

pub const MASTER: &str = "correct horse";

pub fn turn_on(store: &mut Store, delete: &[String]) -> Result<Vec<Warning>, MasterError> {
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
