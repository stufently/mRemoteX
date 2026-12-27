//! Encrypts as mRemoteNG does, for files that `scripts/confcons_vectors.py` does not make.

use aes_gcm::aead::consts::U16;
use aes_gcm::aes::Aes256;
use aes_gcm::{AeadInOut, AesGcm, KeyInit};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use pbkdf2::pbkdf2_hmac_array;
use sha1::Sha1;

use crate::sample::{Item, content, xml_with};

pub const DEFAULT: &str = "mR3m";

pub fn seal(text: &str, password: &str) -> String {
    seal_with(text.as_bytes(), password, 1000)
}

pub fn seal_with(text: &[u8], password: &str, iterations: u32) -> String {
    let (salt, nonce) = ([7; 16], [9; 16]);
    let key = pbkdf2_hmac_array::<Sha1, 32>(password.as_bytes(), &salt, iterations);
    let mut body = text.to_vec();
    let tag = AesGcm::<Aes256, U16>::new(&key.into())
        .encrypt_inout_detached(&nonce.into(), &salt, body.as_mut_slice().into())
        .unwrap();
    STANDARD.encode([&salt[..], &nonce, &body, &tag].concat())
}

/// The attributes of a file with this password.
pub fn root(password: &str, iterations: u32, full: bool) -> String {
    let protected = seal_with(b"ThisIsProtected", password, iterations);
    format!(
        "EncryptionEngine=\"AES\" BlockCipherMode=\"GCM\" KdfIterations=\"{iterations}\" \
        FullFileEncryption=\"{full}\" Protected=\"{protected}\""
    )
}

/// With the standard password.
pub fn sealed(items: &[Item]) -> String {
    xml_with("2.9", &root(DEFAULT, 1000, false), &content(items))
}

/// Encrypted as a whole, with the standard password.
pub fn sealed_whole(inside: &str) -> String {
    xml_with("2.9", &root(DEFAULT, 1000, true), &seal(inside, DEFAULT))
}
