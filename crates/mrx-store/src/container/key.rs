//! The key of the content, and how a master password opens it.

use aes_gcm::{AeadInOut, Aes256Gcm, KeyInit, Tag};
use argon2::{Algorithm, Argon2, Block, Params, Version};
use secrecy::{ExposeSecret, SecretString};
use zeroize::Zeroizing;

use super::{NONCE, SealError, TAG};

const KEY: usize = 32;
const SALT: usize = 16;
const PURPOSE: &[u8] = b"mremotex key v1";

/// How much work it is to try one password.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Kdf {
    pub m_kib: u32,
    pub t: u32,
    pub p: u32,
}

impl Kdf {
    pub const DEFAULT: Self = Self {
        m_kib: 131_072,
        t: 3,
        p: 1,
    };

    /// The least that is read. For tests, which would take too long otherwise.
    pub const MIN: Self = Self {
        m_kib: 19_456,
        t: 1,
        p: 1,
    };

    /// The numbers come from a file. Without limits they could take all the memory.
    pub(super) fn is_allowed(self) -> bool {
        (Self::MIN.m_kib..=1 << 20).contains(&self.m_kib)
            && (Self::MIN.t..=16).contains(&self.t)
            && (Self::MIN.p..=4).contains(&self.p)
    }
}

/// How to get the key of the content.
#[derive(Clone, PartialEq, Eq)]
pub enum KeySlot {
    /// Encrypted by Windows for the user account.
    Dpapi { blob: Vec<u8> },
    /// Encrypted with a key made from the master password.
    Argon2id {
        kdf: Kdf,
        salt: [u8; SALT],
        nonce: [u8; NONCE],
        wrapped: [u8; KEY + TAG],
    },
}

/// The key of the content.
pub struct DataKey(Zeroizing<[u8; KEY]>);

impl DataKey {
    pub fn random() -> Result<Self, SealError> {
        let mut key = Zeroizing::new([0; KEY]);
        getrandom::fill(key.as_mut_slice()).map_err(|_| SealError::NoRandom)?;
        Ok(Self(key))
    }

    /// None: the length is wrong.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut key = Zeroizing::new([0; KEY]);
        if bytes.len() != KEY {
            return None;
        }
        key.copy_from_slice(bytes);
        Some(Self(key))
    }

    /// Only for the protection by the system.
    pub fn expose(&self) -> &[u8; KEY] {
        &self.0
    }

    pub(super) fn cipher(&self) -> Aes256Gcm {
        Aes256Gcm::new((&*self.0).into())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, thiserror::Error)]
pub enum UnlockError {
    #[error("the master password is wrong")]
    WrongPassword,
    #[error("not enough memory for the key")]
    NoMemory,
}

pub fn wrap_with_password(
    key: &DataKey,
    password: &SecretString,
    kdf: Kdf,
) -> Result<KeySlot, SealError> {
    if !kdf.is_allowed() {
        return Err(SealError::BadSlot);
    }
    let mut salt = [0; SALT];
    let mut nonce = [0; NONCE];
    getrandom::fill(&mut salt).map_err(|_| SealError::NoRandom)?;
    getrandom::fill(&mut nonce).map_err(|_| SealError::NoRandom)?;

    let password_key = password_key(password, kdf, &salt).ok_or(SealError::NoMemory)?;
    let mut text = Zeroizing::new(*key.0);
    let tag = password_key
        .cipher()
        .encrypt_inout_detached(
            &nonce.into(),
            &numbers(kdf, &salt),
            text.as_mut_slice().into(),
        )
        .map_err(|_| SealError::TooLarge)?;
    let mut wrapped = [0; KEY + TAG];
    wrapped[..KEY].copy_from_slice(text.as_slice());
    wrapped[KEY..].copy_from_slice(&tag);
    Ok(KeySlot::Argon2id {
        kdf,
        salt,
        nonce,
        wrapped,
    })
}

/// A slot of `read_header` with a master password. No password opens any other slot.
pub fn unwrap_with_password(
    slot: &KeySlot,
    password: &SecretString,
) -> Result<DataKey, UnlockError> {
    let KeySlot::Argon2id {
        kdf,
        salt,
        nonce,
        wrapped,
    } = slot
    else {
        return Err(UnlockError::WrongPassword);
    };
    let password_key = password_key(password, *kdf, salt).ok_or(UnlockError::NoMemory)?;
    let (text, tag) = wrapped
        .split_last_chunk::<TAG>()
        .ok_or(UnlockError::WrongPassword)?;
    let mut key = DataKey::from_bytes(text).ok_or(UnlockError::WrongPassword)?;
    password_key
        .cipher()
        .decrypt_inout_detached(
            &(*nonce).into(),
            &numbers(*kdf, salt),
            key.0.as_mut_slice().into(),
            &Tag::from(*tag),
        )
        .map_err(|_| UnlockError::WrongPassword)?;
    Ok(key)
}

/// None: the numbers are not allowed, or there is not enough memory.
fn password_key(password: &SecretString, kdf: Kdf, salt: &[u8; SALT]) -> Option<DataKey> {
    if !kdf.is_allowed() {
        return None;
    }
    let params = Params::new(kdf.m_kib, kdf.t, kdf.p, Some(KEY)).ok()?;
    // Our own memory: argon2 does not wipe what it allocates, and the key can be
    // computed from the last block.
    let mut memory = Zeroizing::new(Vec::new());
    memory.try_reserve_exact(params.block_count()).ok()?;
    memory.resize(params.block_count(), Block::default());
    let mut key = Zeroizing::new([0; KEY]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into_with_memory(
            password.expose_secret().as_bytes(),
            salt,
            key.as_mut_slice(),
            memory.as_mut_slice(),
        )
        .ok()?;
    Some(DataKey(key))
}

/// What AES-GCM checks together with the wrapped key.
fn numbers(kdf: Kdf, salt: &[u8; SALT]) -> Vec<u8> {
    let mut bytes = PURPOSE.to_vec();
    for number in [kdf.m_kib, kdf.t, kdf.p] {
        bytes.extend_from_slice(&number.to_le_bytes());
    }
    bytes.extend_from_slice(salt);
    bytes
}
