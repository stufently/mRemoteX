//! Why a file cannot be used.

use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug, thiserror::Error)]
pub enum FileError {
    #[error("the file is damaged: {0}")]
    Damaged(Place),
    #[error("the file is from a newer version of the program (format {version})")]
    Newer { version: u32 },
}

/// Where a file is damaged. Never what is there: it could be a password.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Signature,
    Version,
    /// Longer than `MAX_FILE`.
    Size,
    Checksum,
    Header,
    /// The encrypted part, or what it is said to be.
    Content,
    Json {
        line: usize,
        column: usize,
    },
    /// Folders and servers that do not make a tree.
    Nodes,
    Secrets,
    /// The list of open files in a vault.
    OpenFiles,
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let place = match self {
            Self::Signature => "signature",
            Self::Version => "version",
            Self::Size => "size",
            Self::Checksum => "checksum",
            Self::Header => "header",
            Self::Content => "content",
            Self::Json { line, column } => return write!(f, "line {line}, column {column}"),
            Self::Nodes => "list of servers",
            Self::Secrets => "list of passwords",
            Self::OpenFiles => "list of open files",
        };
        f.write_str(place)
    }
}
