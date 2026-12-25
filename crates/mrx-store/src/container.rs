//! The encrypted file. Only its key opens what is inside.
//!
//! In this order: "MRXSTORE", the version and the length of the header (u32, little
//! endian), the header (JSON), a nonce, the content under AES-256-GCM, and SHA-256 of all
//! that. The sum tells a damaged file from a wrong password. It does not stop somebody who
//! changes the file on purpose: AES-GCM does, and it covers everything before the nonce.

mod header;
mod key;
#[cfg(test)]
mod tests;

use aes_gcm::{AeadInOut, Tag};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

use crate::disk::MAX_FILE;
use crate::error::{FileError, Place};
pub use key::{DataKey, Kdf, KeySlot, UnlockError, unwrap_with_password, wrap_with_password};

const SIGNATURE: &[u8; 8] = b"MRXSTORE";
const VERSION: u32 = 1;
const MAX_HEADER: usize = 65_536;
/// Signature, version, length of the header.
const START: usize = 16;
const NONCE: usize = 12;
const TAG: usize = 16;
const SUM: usize = 32;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Content {
    Secrets,
    Vault,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, thiserror::Error)]
pub enum SealError {
    #[error("the file would be too large")]
    TooLarge,
    #[error("not enough memory for the key")]
    NoMemory,
    #[error("the system gives no random numbers")]
    NoRandom,
    /// It could be written, but not read again.
    #[error("the settings of the key are not allowed")]
    BadSlot,
}

/// A file with a valid sum and header. Its content is still encrypted.
pub struct Sealed<'a> {
    content: Content,
    slot: KeySlot,
    /// All before the nonce.
    head: &'a [u8],
    nonce: [u8; NONCE],
    body: &'a [u8],
    tag: [u8; TAG],
}

/// Encrypts the content with a new nonce.
pub fn seal(
    content: Content,
    slot: &KeySlot,
    key: &DataKey,
    plain: &[u8],
) -> Result<Vec<u8>, SealError> {
    let header = header::to_json(content, slot).ok_or(SealError::BadSlot)?;
    let header_len = u32::try_from(header.len()).map_err(|_| SealError::BadSlot)?;
    let body = START + header.len() + NONCE;
    let size = body + plain.len() + TAG + SUM;
    if size > MAX_FILE {
        return Err(SealError::TooLarge);
    }
    let mut nonce = [0; NONCE];
    getrandom::fill(&mut nonce).map_err(|_| SealError::NoRandom)?;

    // The plain text is encrypted where it lies. A buffer that grows would leave a copy.
    let mut file = Vec::with_capacity(size);
    file.extend_from_slice(SIGNATURE);
    file.extend_from_slice(&VERSION.to_le_bytes());
    file.extend_from_slice(&header_len.to_le_bytes());
    file.extend_from_slice(&header);
    file.extend_from_slice(&nonce);
    file.extend_from_slice(plain);
    let (start, text) = file.split_at_mut(body);
    let head = &start[..body - NONCE];
    let encrypted = key
        .cipher()
        .encrypt_inout_detached(&nonce.into(), head, text.into());
    let Ok(tag) = encrypted else {
        file.zeroize();
        return Err(SealError::TooLarge);
    };
    file.extend_from_slice(&tag);
    let sum = Sha256::digest(&file);
    file.extend_from_slice(&sum);
    Ok(file)
}

/// All that can be read without a key. A newer version is named before anything else is
/// checked: nothing is known about the rest of such a file.
pub fn read_header(bytes: &[u8]) -> Result<Sealed<'_>, FileError> {
    let damaged = FileError::Damaged;
    if !bytes.starts_with(SIGNATURE) {
        return Err(damaged(Place::Signature));
    }
    match number(bytes, SIGNATURE.len()) {
        Some(VERSION) => {}
        Some(version) if version > VERSION => return Err(FileError::Newer { version }),
        _ => return Err(damaged(Place::Version)),
    }
    if bytes.len() > MAX_FILE {
        return Err(damaged(Place::Size));
    }
    let (rest, sum) = bytes
        .split_last_chunk::<SUM>()
        .ok_or(damaged(Place::Checksum))?;
    if Sha256::digest(rest).as_slice() != sum {
        return Err(damaged(Place::Checksum));
    }

    let header_len = number(rest, SIGNATURE.len() + 4)
        .and_then(|len| usize::try_from(len).ok())
        .filter(|&len| len <= MAX_HEADER)
        .ok_or(damaged(Place::Header))?;
    let (head, rest) = rest
        .split_at_checked(START + header_len)
        .ok_or(damaged(Place::Header))?;
    let (content, slot) = header::from_json(&head[START..]).ok_or(damaged(Place::Header))?;
    let (nonce, rest) = rest
        .split_first_chunk::<NONCE>()
        .ok_or(damaged(Place::Content))?;
    let (body, tag) = rest
        .split_last_chunk::<TAG>()
        .ok_or(damaged(Place::Content))?;
    Ok(Sealed {
        content,
        slot,
        head,
        nonce: *nonce,
        body,
        tag: *tag,
    })
}

fn number(bytes: &[u8], at: usize) -> Option<u32> {
    let bytes = bytes.get(at..)?.first_chunk()?;
    Some(u32::from_le_bytes(*bytes))
}

impl Sealed<'_> {
    /// Refuses a file that holds something else, such as a vault renamed to `secrets.mrx`.
    pub fn expect(self, content: Content) -> Result<Self, FileError> {
        if self.content == content {
            Ok(self)
        } else {
            Err(FileError::Damaged(Place::Content))
        }
    }

    pub fn slot(&self) -> &KeySlot {
        &self.slot
    }

    pub fn open(&self, key: &DataKey) -> Result<Zeroizing<Vec<u8>>, FileError> {
        let mut plain = Zeroizing::new(self.body.to_vec());
        let tag = Tag::from(self.tag);
        key.cipher()
            .decrypt_inout_detached(
                &self.nonce.into(),
                self.head,
                plain.as_mut_slice().into(),
                &tag,
            )
            .map_err(|_| FileError::Damaged(Place::Content))?;
        Ok(plain)
    }
}
