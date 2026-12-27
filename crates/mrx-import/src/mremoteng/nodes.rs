//! From the records of the file to the list for the tree.

use mrx_core::{
    Import, ImportNode, MAX_IMPORT_TEXT_BYTES, MAX_IMPORT_VALUE_BYTES, NodeKind, Origin, clean_line,
};

use super::OpenError;
use super::entries::{Entry, entries, fits, has_tunnel};
use super::keys::Keys;
use super::values::Values;
use super::xml::File;
use crate::contents::Contents;
use crate::note::{NoteKind, Notes};

const NEWEST_VERSION: f64 = 2.9;
const NEEDS_TUNNEL: &str = "Needs an SSH tunnel: a direct connection may not work";

pub(super) fn contents(file: &File) -> Result<Contents, OpenError> {
    let mut notes = Notes::default();
    if file.version > NEWEST_VERSION {
        notes.add_for_file(NoteKind::NewerVersion);
    }
    let entries = entries(file, &mut notes);
    let values = Values::of(&entries);
    let mut keys = Keys::default();
    let mut origins: Vec<Origin> = Vec::with_capacity(entries.len());
    let (mut nodes, mut passwords) = (Vec::with_capacity(entries.len()), Vec::new());
    let mut bytes = 0;
    for (number, entry) in entries.iter().enumerate() {
        let parent = entry.parent.map(|folder| origins[folder].clone());
        let origin = keys.take(entry.record, parent.as_ref(), &entry.name);
        origins.push(origin.clone());
        if values.is_port_used(number) && has_bad_port(entry) {
            notes.add(NoteKind::BadPort, &entry.name);
        }
        if entry.has_password {
            let password = entry.record.password.trim();
            if !file.can_be_decrypted {
                notes.add(NoteKind::PasswordsUnreadable, &entry.name);
            } else if !fits(password) {
                notes.add(NoteKind::BadPassword, &entry.name);
            } else {
                // Decrypted it is shorter.
                bytes += password.len();
                passwords.push((number, password.to_owned()));
            }
        }
        let (own, expects) = if entry.is_folder() {
            (values.folder(number), None)
        } else {
            let (own, expects) = values.connection(number, &origins);
            (own, Some(expects))
        };
        let node = ImportNode {
            origin,
            parent,
            name: entry.name.clone(),
            description: description(entry),
            kind: entry.kind.clone(),
            own,
            password: None,
            expects,
        };
        bytes += node.text_bytes();
        // A long text that many inherit is in each of them: stop before the memory is full.
        if bytes > MAX_IMPORT_TEXT_BYTES {
            return Err(OpenError::TooMany);
        }
        nodes.push(node);
    }
    Ok(Contents {
        import: Import {
            nodes,
            skip_empty_folders: false,
        },
        notes: notes.into_list(),
        passwords,
    })
}

/// mRemoteNG itself writes 0 for a program that needs no port.
fn has_bad_port(entry: &Entry) -> bool {
    let is_foreign = matches!(entry.kind, NodeKind::Foreign { .. });
    let port = entry.record.port.trim();
    entry.port.is_none() && !(is_foreign && (port.is_empty() || port == "0"))
}

/// One line, and as much of it as fits.
fn description(entry: &Entry) -> String {
    let mut text = clean_line(&entry.record.description);
    if entry.is_server() && has_tunnel(entry.record) {
        text = if text.is_empty() {
            NEEDS_TUNNEL.to_owned()
        } else {
            format!("{NEEDS_TUNNEL}. {text}")
        };
    }
    text.truncate(text.floor_char_boundary(MAX_IMPORT_VALUE_BYTES));
    text.truncate(text.trim_end().len());
    text
}
