//! What of a record the tree can take. The rest becomes a note: one bad entry does not
//! spoil the others.

use mrx_core::{
    MAX_IMPORT_VALUE_BYTES, NodeKind, Origin, Protocol, clean_host, clean_line, clean_name,
    is_control_or_break,
};

use super::keys::Keys;
use super::records::{Inherits, Record};
use crate::note::{NoteKind, Notes};

/// Commands came with this format.
const VERSION_WITH_COMMANDS: (u32, u32) = (2, 7);
const UNNAMED: &str = "Unnamed";

pub(super) struct Entry<'a> {
    pub(super) record: &'a Record,
    pub(super) origin: Origin,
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
    /// Its own setting or the one of its folder.
    has_outside_credentials: bool,
}

impl Entry<'_> {
    pub(super) fn is_folder(&self) -> bool {
        self.kind == NodeKind::Folder
    }

    pub(super) fn is_server(&self) -> bool {
        matches!(self.kind, NodeKind::Server { .. })
    }

    /// mRemoteNG itself writes 0 for a program that needs no port.
    pub(super) fn needs_no_port(&self) -> bool {
        let is_foreign = matches!(self.kind, NodeKind::Foreign { .. });
        is_foreign && matches!(self.record.port.trim(), "" | "0")
    }
}

pub(super) fn entries<'a>(
    version: (u32, u32),
    records: &'a [Record],
    notes: &mut Notes,
) -> Vec<Entry<'a>> {
    let mut entries: Vec<Entry> = Vec::with_capacity(records.len());
    let mut keys = Keys::default();
    // Of each record: its number among the entries, if it has one.
    let mut numbers = Vec::with_capacity(records.len());
    for record in records {
        let parent = record.parent.and_then(|folder| numbers[folder]);
        let folder = parent.map(|folder: usize| &entries[folder]);
        let name = name(record, notes);
        let origin = keys.take(record, folder.map(|folder| &folder.origin));
        let has_outside_credentials = if record.inherits.credentials {
            folder.is_some_and(|folder| folder.has_outside_credentials)
        } else {
            names_a_provider(record)
        };
        let entry = kind(record, &name, notes).map(|kind| {
            let (user, command) = user_and_command(version, record, &name, &kind, notes);
            if has_outside_credentials {
                notes.add(NoteKind::OutsideCredentials, &name);
            }
            Entry {
                record,
                origin,
                parent,
                name,
                kind,
                inherits: &record.inherits,
                port: record.port.trim().parse().ok().filter(|&port| port != 0),
                user,
                command,
                has_password: !record.inherits.password && !record.password.trim().is_empty(),
                has_outside_credentials,
            }
        });
        numbers.push(entry.is_some().then_some(entries.len()));
        entries.extend(entry);
    }
    entries
}

/// Empty where they are inherited or cannot be taken.
fn user_and_command<'a>(
    version: (u32, u32),
    record: &'a Record,
    name: &str,
    kind: &NodeKind,
    notes: &mut Notes,
) -> (&'a str, &'a str) {
    let mut own_line = |text: &'a str, is_inherited: bool, bad: NoteKind| {
        if is_inherited {
            return "";
        }
        if !fits(text) || text.contains(is_control_or_break) {
            notes.add(bad, name);
            return "";
        }
        text
    };
    let inherits = &record.inherits;
    let user = own_line(&record.user, inherits.user, NoteKind::BadUser);
    let is_foreign = matches!(kind, NodeKind::Foreign { .. });
    let command = if version >= VERSION_WITH_COMMANDS && !is_foreign {
        own_line(&record.command, inherits.command, NoteKind::BadCommand)
    } else {
        ""
    };
    (user, command)
}

fn names_a_provider(record: &Record) -> bool {
    let provider = record.credentials_from.trim();
    !provider.is_empty() && !provider.eq_ignore_ascii_case("None")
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

/// None: it is skipped, never a folder.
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
            notes.add(NoteKind::ForeignAddress, name);
            host.clear();
        }
        // mRemoteNG takes an entry without a protocol for RDP.
        let protocol = Some(protocol).filter(|protocol| !protocol.is_empty());
        let protocol = protocol.unwrap_or_else(|| "RDP".to_owned());
        NodeKind::Foreign { protocol, host }
    };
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
