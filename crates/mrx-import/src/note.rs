//! What the window tells about a file: what was left out or changed, and for whom.

use std::fmt::{Debug, Formatter, Result};

#[derive(Clone, PartialEq, Eq)]
pub struct Note {
    pub kind: NoteKind,
    /// The nodes it is about, as they are named in the tree. Empty: about the whole file.
    /// For `BadInclude` the paths, as they stand in the file.
    pub names: Vec<String>,
    /// How often an `Unsupported` setting is in the file. 0 for all others.
    pub times: usize,
}

#[derive(Clone, PartialEq, Eq)]
pub enum NoteKind {
    /// Skipped: a server without an address.
    NoAddress,
    /// Skipped: a server whose address is not valid or too long.
    BadAddress,
    /// The address of a foreign connection is too long: it comes without it.
    ForeignAddress,
    /// Skipped: the protocol has a name that is too long.
    BadProtocol,
    /// The name is too long: the address stands for it.
    BadName,
    /// Port 22 stands for it.
    BadPort,
    /// Too long, more than one line or not to be known: comes without the user.
    BadUser,
    /// This server comes without some of its key files: their paths cannot be known.
    BadKey,
    /// This server comes only with its first key files.
    TooManyKeys,
    /// Files that were not read: on the network, not a file, not readable or too much to
    /// look for. Servers can be missing.
    BadInclude,
    /// Too long or more than one line: comes without the command.
    BadCommand,
    /// The password of this node cannot be read or saved.
    BadPassword,
    /// Version 1 of SSH. The server comes, but only version 2 is spoken here.
    Ssh1,
    /// The server is behind a tunnel, which is not opened here.
    Tunnel,
    /// The file is of a newer version than the ones that are known.
    NewerVersion,
    /// Passwords are encrypted in a way that is not supported: these come without one.
    PasswordsUnreadable,
    /// User and password come from a password manager.
    OutsideCredentials,
    /// A setting of this name is not supported.
    Unsupported(String),
}

/// How many names there are, not which.
impl Debug for Note {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "{:?} of {}", self.kind, self.names.len())
    }
}

impl Debug for NoteKind {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str(match self {
            Self::NoAddress => "NoAddress",
            Self::BadAddress => "BadAddress",
            Self::ForeignAddress => "ForeignAddress",
            Self::BadProtocol => "BadProtocol",
            Self::BadName => "BadName",
            Self::BadPort => "BadPort",
            Self::BadUser => "BadUser",
            Self::BadKey => "BadKey",
            Self::TooManyKeys => "TooManyKeys",
            Self::BadInclude => "BadInclude",
            Self::BadCommand => "BadCommand",
            Self::BadPassword => "BadPassword",
            Self::Ssh1 => "Ssh1",
            Self::Tunnel => "Tunnel",
            Self::NewerVersion => "NewerVersion",
            Self::PasswordsUnreadable => "PasswordsUnreadable",
            Self::OutsideCredentials => "OutsideCredentials",
            // The name stood in the file.
            Self::Unsupported(_) => "Unsupported",
        })
    }
}

/// One note for each kind.
#[derive(Default)]
pub(crate) struct Notes(Vec<Note>);

impl Notes {
    pub(crate) fn add(&mut self, kind: NoteKind, name: &str) {
        self.of(kind).names.push(name.to_owned());
    }

    pub(crate) fn add_for_file(&mut self, kind: NoteKind) {
        self.of(kind);
    }

    pub(crate) fn add_setting(&mut self, name: &str, times: usize) {
        self.of(NoteKind::Unsupported(name.to_owned())).times += times;
    }

    pub(crate) fn into_list(self) -> Vec<Note> {
        self.0
    }

    fn of(&mut self, kind: NoteKind) -> &mut Note {
        let place = self.0.iter().position(|note| note.kind == kind);
        let place = place.unwrap_or_else(|| {
            let names = Vec::new();
            self.0.push(Note {
                kind,
                names,
                times: 0,
            });
            self.0.len() - 1
        });
        &mut self.0[place]
    }
}
