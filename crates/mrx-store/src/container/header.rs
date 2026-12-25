//! The header of the encrypted file. It is not secret.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};

use super::{Content, Kdf, KeySlot, MAX_HEADER};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    content: Content,
    key: Slot,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
enum Slot {
    Dpapi(String),
    Argon2id {
        m_kib: u32,
        t: u32,
        p: u32,
        salt: String,
        nonce: String,
        wrapped: String,
    },
}

/// None: such a header would not be read again.
pub(super) fn to_json(content: Content, slot: &KeySlot) -> Option<Vec<u8>> {
    let key = match slot {
        KeySlot::Dpapi { blob } => Slot::Dpapi(STANDARD.encode(blob)),
        KeySlot::Argon2id {
            kdf,
            salt,
            nonce,
            wrapped,
        } => Slot::Argon2id {
            m_kib: kdf.m_kib,
            t: kdf.t,
            p: kdf.p,
            salt: STANDARD.encode(salt),
            nonce: STANDARD.encode(nonce),
            wrapped: STANDARD.encode(wrapped),
        },
    };
    let json = serde_json::to_vec(&Header { content, key }).ok()?;
    let allowed = json.len() <= MAX_HEADER && kdf_is_allowed(slot);
    allowed.then_some(json)
}

pub(super) fn from_json(json: &[u8]) -> Option<(Content, KeySlot)> {
    let header: Header = serde_json::from_slice(json).ok()?;
    let slot = match header.key {
        Slot::Dpapi(blob) => KeySlot::Dpapi {
            blob: STANDARD.decode(blob).ok()?,
        },
        Slot::Argon2id {
            m_kib,
            t,
            p,
            salt,
            nonce,
            wrapped,
        } => KeySlot::Argon2id {
            kdf: Kdf { m_kib, t, p },
            salt: exactly(&salt)?,
            nonce: exactly(&nonce)?,
            wrapped: exactly(&wrapped)?,
        },
    };
    kdf_is_allowed(&slot).then_some((header.content, slot))
}

fn kdf_is_allowed(slot: &KeySlot) -> bool {
    match slot {
        KeySlot::Dpapi { .. } => true,
        KeySlot::Argon2id { kdf, .. } => kdf.is_allowed(),
    }
}

fn exactly<const N: usize>(text: &str) -> Option<[u8; N]> {
    STANDARD.decode(text).ok()?.try_into().ok()
}
