//! The protection of Windows (DPAPI). Not written yet.

use zeroize::Zeroizing;

use crate::protect::{KeyProtector, ProtectError};

pub struct Dpapi;

impl KeyProtector for Dpapi {
    fn protect(&self, _key: &[u8]) -> Result<Vec<u8>, ProtectError> {
        Err(ProtectError::Unavailable)
    }

    fn unprotect(&self, _blob: &[u8]) -> Result<Zeroizing<Vec<u8>>, ProtectError> {
        Err(ProtectError::Unavailable)
    }
}
