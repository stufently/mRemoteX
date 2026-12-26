//! The protection of Windows (DPAPI): only the same user account can undo it.

use std::ptr::{null, null_mut};
use std::slice;

use windows_sys::Win32::Foundation::{ERROR_INVALID_PARAMETER, GetLastError, LocalFree};
use windows_sys::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows_sys::core::BOOL;
use zeroize::{Zeroize, Zeroizing};

use crate::protect::{KeyProtector, ProtectError};

/// Not a secret: it only keeps data of other programs from being taken for ours. A part
/// of the file format, so it never changes.
const PURPOSE: &[u8] = b"mRemoteX secrets v1";

/// Without `CRYPTPROTECT_LOCAL_MACHINE`: that would let every account of the computer in.
const FLAGS: u32 = CRYPTPROTECT_UI_FORBIDDEN;

pub struct Dpapi;

impl KeyProtector for Dpapi {
    fn protect(&self, key: &[u8]) -> Result<Vec<u8>, ProtectError> {
        let blob = call(key, |input, purpose, output| {
            // SAFETY: `call` gives valid pointers. The others may be null.
            unsafe { CryptProtectData(input, null(), purpose, null(), null(), FLAGS, output) }
        })?;
        Ok(blob.bytes().to_vec())
    }

    fn unprotect(&self, blob: &[u8]) -> Result<Zeroizing<Vec<u8>>, ProtectError> {
        let key = call(blob, |input, purpose, output| {
            // SAFETY: as above.
            unsafe { CryptUnprotectData(input, null_mut(), purpose, null(), null(), FLAGS, output) }
        })?;
        Ok(Zeroizing::new(key.bytes().to_vec()))
    }
}

/// Both functions take the data and the purpose, and give new memory.
fn call(
    data: &[u8],
    function: impl FnOnce(
        *const CRYPT_INTEGER_BLOB,
        *const CRYPT_INTEGER_BLOB,
        *mut CRYPT_INTEGER_BLOB,
    ) -> BOOL,
) -> Result<SystemMemory, ProtectError> {
    let (input, purpose) = (borrowed(data)?, borrowed(PURPOSE)?);
    let mut output = SystemMemory(CRYPT_INTEGER_BLOB::default());
    if function(&raw const input, &raw const purpose, &raw mut output.0) == 0 {
        // SAFETY: the function only reads a number of this thread.
        let code = unsafe { GetLastError() };
        return Err(ProtectError::Refused { code });
    }
    Ok(output)
}

/// Windows only reads it, although the pointer allows more.
fn borrowed(bytes: &[u8]) -> Result<CRYPT_INTEGER_BLOB, ProtectError> {
    let length = u32::try_from(bytes.len()).map_err(|_| ProtectError::Refused {
        code: ERROR_INVALID_PARAMETER,
    })?;
    Ok(CRYPT_INTEGER_BLOB {
        cbData: length,
        pbData: bytes.as_ptr().cast_mut(),
    })
}

/// Memory that Windows has given to us. It can hold the key, so it is wiped.
struct SystemMemory(CRYPT_INTEGER_BLOB);

impl SystemMemory {
    fn bytes(&self) -> &[u8] {
        if self.0.pbData.is_null() {
            return &[];
        }
        // SAFETY: Windows has written this many bytes there, and they are ours until the drop.
        unsafe { slice::from_raw_parts(self.0.pbData, self.0.cbData as usize) }
    }
}

impl Drop for SystemMemory {
    fn drop(&mut self) {
        if self.0.pbData.is_null() {
            return;
        }
        // SAFETY: as in `bytes`. The memory is from `LocalAlloc` and is freed once.
        unsafe {
            slice::from_raw_parts_mut(self.0.pbData, self.0.cbData as usize).zeroize();
            LocalFree(self.0.pbData.cast());
        }
    }
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::Security::Cryptography::CRYPTPROTECT_LOCAL_MACHINE;

    use super::*;

    #[test]
    fn other_accounts_do_not_get_the_key() {
        assert_eq!(FLAGS & CRYPTPROTECT_LOCAL_MACHINE, 0);
    }

    #[test]
    fn the_blob_opens_only_for_this_purpose() {
        let blob = Dpapi.protect(&[7; 32]).unwrap();
        let opened = call(&blob, |input, _, output| {
            // SAFETY: as in `unprotect`.
            unsafe { CryptUnprotectData(input, null_mut(), null(), null(), null(), FLAGS, output) }
        });
        assert!(opened.is_err());
    }
}
