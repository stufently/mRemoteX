//! How mRemoteNG encrypts a text: base64 of a salt, a nonce, the text and a tag. The key is
//! made from the password and the salt, so every text has its own one.

use aes_gcm::aead::consts::U16;
use aes_gcm::aes::Aes256;
use aes_gcm::{AeadInOut, AesGcm, KeyInit, Tag};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use pbkdf2::pbkdf2_hmac;
use secrecy::{ExposeSecret, SecretString};
use sha1::Sha1;
use zeroize::Zeroizing;

use super::header::Encryption;

const SALT: usize = 16;
const NONCE: usize = 16;
const TAG: usize = 16;
const KEY: usize = 32;

/// The one of a file for which nobody has set a password.
const STANDARD_PASSWORD: &str = "mR3m";
const PROOFS: [&[u8]; 2] = [b"ThisIsNotProtected", b"ThisIsProtected"];

/// Says nothing about the reason.
#[derive(Clone, Copy, PartialEq, Eq, Debug, thiserror::Error)]
#[error("the password is wrong")]
pub struct WrongPassword;

/// The right password of a file. It has no `Debug`.
pub struct FileKey {
    /// One byte for each letter.
    password: Zeroizing<Vec<u8>>,
    iterations: u32,
}

impl FileKey {
    /// None: the standard password. Takes the time of one text.
    pub(super) fn new(
        encryption: &Encryption,
        master: Option<&SecretString>,
    ) -> Result<Self, WrongPassword> {
        let text = master.map_or(STANDARD_PASSWORD, |master| master.expose_secret());
        // Its full size from the start: one that grows leaves copies behind.
        let mut password = Zeroizing::new(Vec::with_capacity(text.len()));
        for letter in text.chars() {
            // mRemoteNG cannot encrypt with any other letter.
            password.push(u8::try_from(letter).map_err(|_| WrongPassword)?);
        }
        let key = Self {
            password,
            iterations: encryption.iterations,
        };
        let proof = key.decrypt(&encryption.proof).ok_or(WrongPassword)?;
        if PROOFS.contains(&proof.as_slice()) {
            Ok(key)
        } else {
            Err(WrongPassword)
        }
    }

    /// None: it is damaged, or encrypted with something else.
    pub(super) fn decrypt(&self, text: &str) -> Option<Zeroizing<Vec<u8>>> {
        let bytes = decode(text)?;
        let (salt, rest) = bytes.split_first_chunk::<SALT>()?;
        let (nonce, rest) = rest.split_first_chunk::<NONCE>()?;
        let (body, tag) = rest.split_last_chunk::<TAG>()?;
        let mut key = Zeroizing::new([0; KEY]);
        pbkdf2_hmac::<Sha1>(&self.password, salt, self.iterations, key.as_mut_slice());
        let mut plain = Zeroizing::new(body.to_vec());
        AesGcm::<Aes256, U16>::new((&*key).into())
            .decrypt_inout_detached(
                &(*nonce).into(),
                salt,
                plain.as_mut_slice().into(),
                &Tag::from(*tag),
            )
            .ok()?;
        Some(plain)
    }

    pub(crate) fn decrypt_password(&self, text: &str) -> Option<SecretString> {
        let plain = self.decrypt(text)?;
        str::from_utf8(&plain).ok().map(SecretString::from)
    }
}

/// Can it be one of the known texts? Encryption does not change the length.
pub(super) fn is_proof(text: &str) -> bool {
    let is_known = |length| {
        PROOFS
            .iter()
            .any(|it| SALT + NONCE + it.len() + TAG == length)
    };
    decode(text).is_some_and(|bytes| is_known(bytes.len()))
}

fn decode(text: &str) -> Option<Vec<u8>> {
    let letters = text.bytes().filter(|byte| !byte.is_ascii_whitespace());
    STANDARD.decode(letters.collect::<Vec<_>>()).ok()
}
