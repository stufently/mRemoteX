//! One server, with everything in its settings replaced.

use std::path::PathBuf;

use mrx_core::{
    Expect, ExpectedLogin, ExpectedPassword, ImportNode, NodeKind, Props, Protocol, clean_host,
    clean_name,
};

use super::Machine;
use super::config::Proxy;
use super::expand::{expand, expand_path};
use super::nodes::{auth, is_good, is_good_path, origin, short};
use super::resolve::Settings;
use crate::note::{NoteKind, Notes};

/// Of one server. A real one has a few, and a server counts them as wrong logins.
const MAX_KEYS: usize = 50;
const SSH_PORT: u16 = 22;

/// None: it has no address that can be used.
pub(super) fn server(
    name: &str,
    settings: &Settings,
    machine: &Machine,
    notes: &mut Notes,
) -> Option<ImportNode> {
    let shown = clean_name(&short(name)).unwrap_or_default();
    let Some(host) = address(name, settings).filter(|_| is_good(name) && !shown.is_empty()) else {
        notes.add(NoteKind::BadAddress, &shown);
        return None;
    };
    let port = settings.port.map(|port| {
        port.unwrap_or_else(|| {
            notes.add(NoteKind::BadPort, &shown);
            SSH_PORT
        })
    });
    let port_text = port.unwrap_or(SSH_PORT).to_string();
    let mut tokens = vec![
        ('n', name),
        ('h', &host),
        ('p', &port_text),
        ('u', &machine.user),
    ];
    tokens.extend(machine.home.to_str().map(|home| ('d', home)));
    let user = settings.user.map(|user| {
        let user = expand(user, &tokens, Some(machine)).filter(|user| is_good(user));
        // Without one, and not with that of the folder: it belongs to somebody else.
        user.unwrap_or_else(|| {
            notes.add(NoteKind::BadUser, &shown);
            String::new()
        })
    });
    // Of a user that is not known no path can be made.
    let remote = user.as_deref().unwrap_or(&machine.user);
    if !remote.is_empty() {
        tokens.push(('r', remote));
    }
    let keys = keys(&shown, settings, &tokens, machine, notes);
    let needs = match settings.proxy {
        Some(Proxy::Jump) => Some("ProxyJump"),
        Some(Proxy::Command) => Some("ProxyCommand"),
        Some(Proxy::None | Proxy::NoJump) | None => None,
    };
    if needs.is_some() {
        notes.add(NoteKind::Tunnel, &shown);
    }
    let description = needs.map(|it| format!("Needs {it}: a direct connection may not work"));
    let expected_user = match &user {
        Some(user) => Expect::Exactly(Some(user.clone()).filter(|user| !user.is_empty())),
        None => Expect::FromFolder,
    };
    Some(ImportNode {
        origin: origin(name),
        parent: Some(origin("")),
        name: shown,
        description: description.unwrap_or_default(),
        kind: NodeKind::Server {
            protocol: Protocol::Ssh,
            host,
        },
        own: Props {
            port,
            user,
            auth: keys.as_ref().map(|keys| auth(!keys.is_empty())),
            key_files: keys,
            ..Props::default()
        },
        password: None,
        expects: Some(ExpectedLogin {
            port: Expect::Exactly(port.unwrap_or(SSH_PORT)),
            user: expected_user,
            command: None,
            password: ExpectedPassword::Ask,
        }),
    })
}

/// As `ssh` looks it up: in lower case, if it is a name. The zone of an IPv6 address is the
/// name of a network card.
fn address(name: &str, settings: &Settings) -> Option<String> {
    let host = match settings.host {
        Some(host) => expand(host, &[('h', name)], None)?,
        None => name.to_owned(),
    };
    let host = clean_host(&host).filter(|host| is_good(host))?;
    let is_name = !host.contains(':');
    Some(if is_name {
        host.to_ascii_lowercase()
    } else {
        host
    })
}

/// None: the file names no key. An empty list keeps the keys of the folder away.
fn keys(
    shown: &str,
    settings: &Settings,
    tokens: &[(char, &str)],
    machine: &Machine,
    notes: &mut Notes,
) -> Option<Vec<PathBuf>> {
    if settings.keys.is_empty() {
        return None;
    }
    let mut keys = Vec::new();
    let (mut has_bad, mut has_more) = (false, settings.has_more_keys);
    for key in &settings.keys {
        if key.eq_ignore_ascii_case("none") {
            continue;
        }
        if keys.len() == MAX_KEYS {
            has_more = true;
            break;
        }
        match expand_path(key, tokens, machine).filter(|path| is_good_path(path)) {
            Some(path) if !keys.contains(&path) => keys.push(path),
            Some(_) => {}
            None => has_bad = true,
        }
    }
    if has_bad {
        notes.add(NoteKind::BadKey, shown);
    }
    if has_more {
        notes.add(NoteKind::TooManyKeys, shown);
    }
    Some(keys)
}
