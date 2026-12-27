//! What was left out or changed in an import, and why.

use mrx_import::{Note, NoteKind};

use super::import_report::{BAD_ADDRESS, BAD_PROTOCOL, NO_ADDRESS, count};

/// The names come under it. Not for what `import_skipped` counts.
pub fn import_note(note: &Note) -> String {
    let servers = |one: &str, many: &str| count(note.names.len(), one, many);
    match &note.kind {
        NoteKind::NoAddress => format!("{}: {NO_ADDRESS}.", servers("server", "servers")),
        NoteKind::BadProtocol => {
            format!("{}: {BAD_PROTOCOL}.", servers("connection", "connections"))
        }
        NoteKind::BadAddress => format!("{}: {BAD_ADDRESS}.", servers("server", "servers")),
        NoteKind::ForeignAddress => format!(
            "{} without the address: it is not valid.",
            servers("connection comes", "connections come")
        ),
        NoteKind::BadName => format!(
            "{} a name that is too long. The address stands for it.",
            servers("connection has", "connections have")
        ),
        NoteKind::BadPort => format!(
            "{} a port that is not valid. Port 22 stands for it.",
            servers("connection has", "connections have")
        ),
        NoteKind::BadUser => format!(
            "{} without the user: it is too long or cannot be known.",
            servers("connection comes", "connections come")
        ),
        NoteKind::BadKey => format!(
            "{} without some key files: their paths cannot be known.",
            servers("server comes", "servers come")
        ),
        NoteKind::TooManyKeys => format!(
            "{} too many key files. Only the first 50 come.",
            servers("server has", "servers have")
        ),
        NoteKind::BadInclude => format!(
            "{} not read, so servers can be missing:",
            servers("included file was", "included files were")
        ),
        NoteKind::BadCommand => format!(
            "{} without the command after login: it is too long or has more than one line.",
            servers("connection comes", "connections come")
        ),
        NoteKind::BadPassword => format!(
            "{} without the password: it cannot be read or saved.",
            servers("connection comes", "connections come")
        ),
        NoteKind::Ssh1 => format!(
            "{} SSH 1 in mRemoteNG. mRemoteX uses SSH 2 only.",
            servers("server uses", "servers use")
        ),
        NoteKind::Tunnel => format!(
            "{} a tunnel or a proxy, which mRemoteX does not open. A direct connection may not \
             work.",
            servers("server needs", "servers need")
        ),
        NoteKind::NewerVersion => "The file is of a newer version than mRemoteX knows. Something \
             can be missing."
            .to_owned(),
        NoteKind::PasswordsUnreadable => format!(
            "{} without the password: the file is encrypted in a way that mRemoteX does not \
             support.",
            servers("connection comes", "connections come")
        ),
        NoteKind::OutsideCredentials => format!(
            "{} the user and the password from a password manager. They do not come.",
            servers("connection has", "connections have")
        ),
        NoteKind::Unsupported(setting) => {
            let setting = crate::visible::visible_text(setting);
            format!(
                "{setting}: not supported, {} in the file.",
                times(note.times)
            )
        }
    }
}

fn times(number: usize) -> String {
    count(number, "time", "times")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_note_has_words() {
        let kinds = [
            (NoteKind::NoAddress, "2 servers: no address"),
            (NoteKind::BadAddress, "2 servers: the address is not"),
            (
                NoteKind::ForeignAddress,
                "2 connections come without the address",
            ),
            (NoteKind::BadProtocol, "2 connections: the name of its"),
            (NoteKind::BadName, "2 connections have a name"),
            (NoteKind::BadPort, "2 connections have a port"),
            (NoteKind::BadUser, "2 connections come without the user"),
            (NoteKind::BadKey, "2 servers come without some key files"),
            (NoteKind::TooManyKeys, "2 servers have too many key files"),
            (NoteKind::BadInclude, "2 included files were not read"),
            (
                NoteKind::BadCommand,
                "2 connections come without the command",
            ),
            (
                NoteKind::BadPassword,
                "2 connections come without the password",
            ),
            (NoteKind::Ssh1, "2 servers use SSH 1"),
            (NoteKind::Tunnel, "2 servers need a tunnel"),
            (NoteKind::NewerVersion, "The file is of a newer version"),
            (
                NoteKind::PasswordsUnreadable,
                "2 connections come without the password: the file",
            ),
            (NoteKind::OutsideCredentials, "2 connections have the user"),
            (
                NoteKind::Unsupported("Fo\u{202e}o".into()),
                "Fo\u{fffd}o: not supported, 3 times",
            ),
        ];
        for (kind, expected) in kinds {
            let names = vec!["a".to_owned(), "b".to_owned()];
            let text = import_note(&Note {
                kind,
                names,
                times: 3,
            });
            assert!(text.starts_with(expected), "{text}");
        }
    }
}
