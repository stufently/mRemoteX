//! `confCons.xml`, the connection file of mRemoteNG. Written by 1.76 (format 2.6) and
//! 1.78 (2.9); the formats between them are known only from its sources.

mod crypto;
mod entries;
mod guard;
mod header;
mod keys;
mod nodes;
mod records;
mod text;
mod values;
mod xml;

use secrecy::SecretString;

use crate::contents::Contents;
pub use crypto::{FileKey, WrongPassword};
use xml::Content;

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

/// What opens the passwords of a file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Protection {
    /// `ConfCons::key` without a password: nobody has set one.
    Standard,
    /// The password that somebody has set.
    Master,
    /// Nothing: they are encrypted in a way that is not supported.
    Unreadable,
}

/// A file that was read and checked.
///
/// `protection`, `key` and `contents` with a key try a password. With many iterations that
/// takes a second, so do not call them in the thread of the window.
pub struct ConfCons {
    file: xml::File,
}

impl ConfCons {
    pub fn open(bytes: &[u8]) -> Result<Self, OpenError> {
        let file = xml::read(&text::decode(bytes)?)?;
        Ok(Self { file })
    }

    pub fn protection(&self) -> Protection {
        if self.file.header.encryption.is_none() {
            Protection::Unreadable
        } else if self.key(None).is_ok() {
            Protection::Standard
        } else {
            Protection::Master
        }
    }

    /// Then even the names can only be read with a key.
    pub fn is_fully_encrypted(&self) -> bool {
        matches!(self.file.content, Content::Encrypted { .. })
    }

    /// Checks the password, so that no other place has to. None: the standard password.
    pub fn key(&self, master: Option<&SecretString>) -> Result<FileKey, WrongPassword> {
        let encryption = self.file.header.encryption.as_ref();
        FileKey::new(encryption.ok_or(WrongPassword)?, master)
    }

    /// All that is in the file, with the passwords still encrypted. The key is needed only
    /// if the file is encrypted as a whole, and must be the one of this file.
    pub fn contents(&self, key: Option<&FileKey>) -> Result<Contents, OpenError> {
        let header = &self.file.header;
        let (text, damaged) = match &self.file.content {
            Content::Open(records) => return nodes::contents(header, records),
            Content::Encrypted { text, damaged } => (text, *damaged),
        };
        let key = key.ok_or(OpenError::NeedsPassword)?;
        let text = key.decrypt(text).ok_or(damaged)?;
        let records = xml::read_inside(&text).map_err(|error| match error {
            OpenError::Damaged { .. } => damaged,
            other => other,
        })?;
        nodes::contents(header, &records)
    }
}
