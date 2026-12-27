//! What the window tells about a file: what was left out or changed, and for whom.

use std::fmt::{Debug, Formatter, Result};

#[derive(Clone, PartialEq, Eq)]
pub struct Note {
    pub kind: NoteKind,
    /// The nodes it is about, as they are named in the tree. Empty: about the whole file.
    pub names: Vec<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub enum NoteKind {
    /// Skipped: a server without an address.
    NoAddress,
    /// The address is not valid or too long. A server is skipped, a foreign connection
    /// comes without it.
    BadAddress,
    /// Skipped: the protocol has a name that is too long.
    BadProtocol,
    /// The name is too long: the address stands for it.
    BadName,
    /// Port 22 stands for it.
    BadPort,
    /// Too long or more than one line: comes without the user.
    BadUser,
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
            Self::BadProtocol => "BadProtocol",
            Self::BadName => "BadName",
            Self::BadPort => "BadPort",
            Self::BadUser => "BadUser",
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

    pub(crate) fn into_list(self) -> Vec<Note> {
        self.0
    }

    fn of(&mut self, kind: NoteKind) -> &mut Note {
        let place = self.0.iter().position(|note| note.kind == kind);
        let place = place.unwrap_or_else(|| {
            let names = Vec::new();
            self.0.push(Note { kind, names });
            self.0.len() - 1
        });
        &mut self.0[place]
    }
}
