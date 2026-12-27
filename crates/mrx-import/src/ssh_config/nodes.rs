//! From the settings of each name to the list for the tree.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use mrx_core::{
    AuthKind, Import, ImportNode, MAX_IMPORT_NODES, MAX_IMPORT_TEXT_BYTES, MAX_IMPORT_VALUE_BYTES,
    NodeKind, Origin, OriginSource, Props, clean_line, is_control_or_break,
};

use super::config::Config;
use super::resolve::Resolver;
use super::server::server;
use super::{Machine, SshConfigError};
use crate::contents::Contents;
use crate::note::{NoteKind, Notes};

const FOLDER: &str = "SSH config";
/// What `ssh` tries without an `IdentityFile`, and in this order.
const STANDARD_KEYS: [&str; 3] = ["id_rsa", "id_ecdsa", "id_ed25519"];

pub(super) fn contents(config: &Config, machine: &Machine) -> Result<Contents, SshConfigError> {
    let mut notes = Notes::default();
    let mut resolver = Resolver::new(config);
    let mut seen = HashSet::new();
    let mut nodes = vec![folder(machine)];
    let mut bytes = nodes[0].text_bytes();
    for name in &config.names {
        if !seen.insert(name) {
            continue;
        }
        let Some(settings) = resolver.settings(name)? else {
            continue;
        };
        let Some(node) = server(name, &settings, machine, &mut notes) else {
            continue;
        };
        bytes += node.text_bytes();
        // One long text for all is in each of them: stop before the memory is full.
        if nodes.len() == MAX_IMPORT_NODES || bytes > MAX_IMPORT_TEXT_BYTES {
            return Err(SshConfigError::TooBig);
        }
        nodes.push(node);
    }
    if nodes.len() == 1 {
        nodes.clear();
    }
    for path in &config.refused {
        notes.add(NoteKind::BadInclude, &short(path));
    }
    for (name, times) in &config.others {
        notes.add_setting(name, *times);
    }
    let import = Import {
        nodes,
        skip_empty_folders: true,
    };
    Ok(Contents::new(import, notes.into_list(), Vec::new()))
}

pub(super) fn origin(key: &str) -> Origin {
    Origin {
        source: OriginSource::SshConfig,
        key: key.to_owned(),
    }
}

/// With what `ssh` uses if the file says nothing: one place to change it for all.
fn folder(machine: &Machine) -> ImportNode {
    let user = Some(&machine.user).filter(|user| !user.is_empty() && is_good(user));
    let keys = STANDARD_KEYS.map(|name| machine.ssh_dir().join(name));
    let keys: Vec<PathBuf> = keys
        .into_iter()
        .filter(|path| is_good_path(path) && path.is_file())
        .collect();
    let has_keys = !keys.is_empty();
    ImportNode {
        origin: origin(""),
        parent: None,
        name: FOLDER.to_owned(),
        description: String::new(),
        kind: NodeKind::Folder,
        own: Props {
            user: user.cloned(),
            auth: Some(auth(has_keys)),
            key_files: has_keys.then_some(keys),
            ..Props::default()
        },
        password: None,
        expects: None,
    }
}

pub(super) fn auth(has_keys: bool) -> AuthKind {
    if has_keys {
        AuthKind::KeyFile
    } else {
        AuthKind::Password
    }
}

/// One line that can be saved, out of a part of the file that is UTF-8.
pub(super) fn is_good(text: &str) -> bool {
    let is_bad = |c| is_control_or_break(c) || c == char::REPLACEMENT_CHARACTER;
    text.len() <= MAX_IMPORT_VALUE_BYTES && !text.contains(is_bad)
}

/// One that is not Unicode cannot be saved.
pub(super) fn is_good_path(path: &Path) -> bool {
    path.to_str().is_some_and(is_good)
}

/// For a note.
pub(super) fn short(text: &str) -> String {
    let mut text = clean_line(text);
    text.truncate(text.floor_char_boundary(MAX_IMPORT_VALUE_BYTES));
    text
}
