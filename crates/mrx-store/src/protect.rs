//! How the key of the saved passwords is kept: the system encrypts it for one account.

use zeroize::Zeroizing;

pub trait KeyProtector: Send + Sync {
    fn protect(&self, key: &[u8]) -> Result<Vec<u8>, ProtectError>;
    fn unprotect(&self, blob: &[u8]) -> Result<Zeroizing<Vec<u8>>, ProtectError>;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, thiserror::Error)]
pub enum ProtectError {
    /// The system does not say why. The code is only for the message.
    #[error("the system refused to protect the passwords (code {code})")]
    Refused { code: u32 },
    #[error("this system cannot protect passwords")]
    Unavailable,
}

/// For a system without such a protection. Passwords are not saved there: there is no
/// weaker way to keep them.
pub struct NoProtector;

impl KeyProtector for NoProtector {
    fn protect(&self, _key: &[u8]) -> Result<Vec<u8>, ProtectError> {
        Err(ProtectError::Unavailable)
    }

    fn unprotect(&self, _blob: &[u8]) -> Result<Zeroizing<Vec<u8>>, ProtectError> {
        Err(ProtectError::Unavailable)
    }
}
