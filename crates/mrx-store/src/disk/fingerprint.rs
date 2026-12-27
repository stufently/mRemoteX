//! What was in a file when somebody looked.

use std::fmt;
use std::io::{self, Read};

use sha2::{Digest, Sha256};

/// The SHA-256 of what is in a file. Never shown: from the sum of a short text one can find the
/// text.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Fingerprint(pub(crate) [u8; 32]);

impl Fingerprint {
    pub(crate) fn of(content: &[u8]) -> Self {
        Self(Sha256::digest(content).into())
    }

    /// Piece by piece, so the file can be longer than the memory. None: there is nothing in it.
    pub(crate) fn of_file(mut file: impl Read) -> io::Result<Option<Self>> {
        let mut sum = Sha256::new();
        let mut piece = vec![0; 1 << 20];
        let mut is_empty = true;
        loop {
            match file.read(&mut piece) {
                Ok(0) => return Ok((!is_empty).then(|| Self(sum.finalize().into()))),
                Ok(length) => {
                    sum.update(&piece[..length]);
                    is_empty = false;
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
    }
}

impl fmt::Debug for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Fingerprint(..)")
    }
}
