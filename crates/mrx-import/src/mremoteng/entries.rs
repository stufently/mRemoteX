//! What of a record the tree can take. The rest becomes a note: one bad entry does not
//! spoil the others.

use mrx_core::{
    MAX_IMPORT_VALUE_BYTES, NodeKind, Protocol, clean_host, clean_line, clean_name,
    is_control_or_break,
};

use super::xml::{File, Inherits, Record};
use crate::note::{NoteKind, Notes};

/// Commands came with this format.
const VERSION_WITH_COMMANDS: f64 = 2.7;
const UNNAMED: &str = "Unnamed";

pub(super) struct Entry<'a> {
    pub(super) record: &'a Record,
    /// The number of its folder among the entries, before this one.
    pub(super) parent: Option<usize>,
    pub(super) name: String,
    pub(super) kind: NodeKind,
    pub(super) inherits: &'a Inherits,
    /// None: it is not a port.
    pub(super) port: Option<u16>,
    /// Empty where it is inherited, as `command`.
    pub(super) user: &'a str,
    pub(super) command: &'a str,
    /// Its own one.
    pub(super) has_password: bool,
}

impl Entry<'_> {
    pub(super) fn is_folder(&self) -> bool {
        self.kind == NodeKind::Folder
    }

    pub(super) fn is_server(&self) -> bool {
        matches!(self.kind, NodeKind::Server { .. })
    }
}

pub(super) fn entries<'a>(file: &'a File, notes: &mut Notes) -> Vec<Entry<'a>> {
    let mut entries = Vec::with_capacity(file.records.len());
    // Of each record: its number among the entries, if it has one.
    let mut numbers = Vec::with_capacity(file.records.len());
    for record in &file.records {
        let parent = record.parent.and_then(|folder| numbers[folder]);
        let entry = entry(file, record, parent, notes);
        numbers.push(entry.is_some().then_some(entries.len()));
        entries.extend(entry);
    }
    entries
}

/// None: it is skipped, never a folder.
fn entry<'a>(
    file: &File,
    record: &'a Record,
    parent: Option<usize>,
    notes: &mut Notes,
) -> Option<Entry<'a>> {
    let name = name(record, notes);
    let kind = kind(record, &name, notes)?;
    let is_server = matches!(kind, NodeKind::Server { .. });
    let inherits = &record.inherits;
    let mut own_line = |text: &'a str, is_inherited: bool, bad: NoteKind| {
        if is_inherited {
            return "";
        }
        if !fits(text) || text.contains(is_control_or_break) {
            notes.add(bad, &name);
            return "";
        }
        text
    };
    let user = own_line(&record.user, inherits.user, NoteKind::BadUser);
    let has_command = file.version >= VERSION_WITH_COMMANDS && (is_server || record.is_folder);
    let command = if has_command {
        own_line(&record.command, inherits.command, NoteKind::BadCommand)
    } else {
        ""
    };
    Some(Entry {
        record,
        parent,
        name,
        kind,
        inherits,
        port: record.port.trim().parse().ok().filter(|&port| port != 0),
        user,
        command,
        has_password: !inherits.password && !record.password.trim().is_empty(),
    })
}

/// Of a node without a good name: its address.
fn name(record: &Record, notes: &mut Notes) -> String {
    let good = |text: &str| clean_name(text).filter(|name| fits(name));
    let name = good(&record.name).or_else(|| good(&clean_line(&record.host)));
    let name = name.unwrap_or_else(|| UNNAMED.to_owned());
    if clean_name(&record.name).is_some_and(|name| !fits(&name)) {
        notes.add(NoteKind::BadName, &name);
    }
    name
}

fn kind(record: &Record, name: &str, notes: &mut Notes) -> Option<NodeKind> {
    if record.is_folder {
        return Some(NodeKind::Folder);
    }
    let protocol = clean_line(&record.protocol);
    let is_ssh1 = protocol.eq_ignore_ascii_case("SSH1");
    let is_server = is_ssh1 || protocol.eq_ignore_ascii_case("SSH2");
    let kind = if is_server {
        if record.host.trim().is_empty() {
            notes.add(NoteKind::NoAddress, name);
            return None;
        }
        let Some(host) = clean_host(&record.host).filter(|host| fits(host)) else {
            notes.add(NoteKind::BadAddress, name);
            return None;
        };
        let protocol = Protocol::Ssh;
        NodeKind::Server { protocol, host }
    } else {
        if !fits(&protocol) {
            notes.add(NoteKind::BadProtocol, name);
            return None;
        }
        let mut host = clean_line(&record.host);
        if !fits(&host) {
            notes.add(NoteKind::BadAddress, name);
            host.clear();
        }
        // mRemoteNG takes an entry without a protocol for RDP.
        let protocol = Some(protocol).filter(|protocol| !protocol.is_empty());
        let protocol = protocol.unwrap_or_else(|| "RDP".to_owned());
        NodeKind::Foreign { protocol, host }
    };
    let credentials = record.credentials_from.trim();
    if !credentials.is_empty() && !credentials.eq_ignore_ascii_case("None") {
        notes.add(NoteKind::OutsideCredentials, name);
    }
    if is_ssh1 {
        notes.add(NoteKind::Ssh1, name);
    }
    if is_server && has_tunnel(record) {
        notes.add(NoteKind::Tunnel, name);
    }
    Some(kind)
}

pub(super) fn has_tunnel(record: &Record) -> bool {
    !record.tunnel.trim().is_empty()
}

pub(super) fn fits(text: &str) -> bool {
    text.len() <= MAX_IMPORT_VALUE_BYTES
}
