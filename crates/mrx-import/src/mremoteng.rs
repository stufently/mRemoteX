//! `confCons.xml`, the connection file of mRemoteNG. Written by 1.76 (format 2.6) and
//! 1.78 (2.9); the formats between them are known only from its sources.

mod entries;
mod guard;
mod keys;
mod nodes;
mod text;
mod values;
mod xml;

use crate::contents::Contents;

/// The texts quote nothing out of the file.
#[derive(Clone, Copy, PartialEq, Eq, Debug, thiserror::Error)]
pub enum OpenError {
    #[error("the file is larger than 32 MB")]
    TooBig,
    #[error("the file has too many connections or too much text")]
    TooMany,
    #[error("this is not a connection file of mRemoteNG")]
    NotConfCons,
    #[error("the file is damaged at line {line}, column {column}")]
    Damaged { line: u32, column: u32 },
    /// As a whole, by a method that is not supported.
    #[error("the file is encrypted in a way that is not supported")]
    EncryptedOtherwise,
    /// As a whole. What is in it can only be read with a key.
    #[error("the file is encrypted")]
    NeedsPassword,
}

/// A file that was read and checked.
pub struct ConfCons {
    file: xml::File,
}

impl ConfCons {
    pub fn open(bytes: &[u8]) -> Result<Self, OpenError> {
        let file = xml::read(&text::decode(bytes)?)?;
        Ok(Self { file })
    }

    /// All that is in the file, without reading a password.
    pub fn contents(&self) -> Result<Contents, OpenError> {
        if self.file.is_encrypted {
            return Err(OpenError::NeedsPassword);
        }
        nodes::contents(&self.file)
    }
}
