//! The panes and the clients in the answer to a poll, and the sessions that they make.

use std::collections::{BTreeMap, BTreeSet};

use super::status::Statuses;
use super::{ClientFound, MAX_NAME, PaneFound, Place, Session};
use crate::SessionKey;
use crate::mark::number;

/// One line for each pane. A group of sessions and a window that is linked twice repeat it.
pub(super) struct Pane<'a> {
    pub key: SessionKey,
    attached: u32,
    window: u32,
    pub pane: u32,
    /// Its program has ended, and tmux keeps the pane.
    pub dead: bool,
    pub terminal: &'a str,
    /// What runs in the foreground, without its folder.
    pub command: &'a str,
    pub program: Program<'a>,
    destroy_unattached: bool,
    name: &'a str,
    place: Place,
}

/// What a program has told tmux 3.9 about itself. Empty: nothing, or an older tmux.
pub(super) struct Program<'a> {
    pub state: &'a str,
    pub kind: &'a str,
    pub name: &'a str,
    pub message: &'a str,
}

pub(super) struct Client {
    pub server: (u32, u64),
    pub found: ClientFound,
}

pub(super) fn pane<'a>(first: &str, parts: &mut impl Iterator<Item = &'a str>) -> Option<Pane<'a>> {
    let pane = Pane {
        key: key(first, parts)?,
        attached: number(parts.next()?)?,
        window: number(parts.next()?.strip_prefix('@')?)?,
        pane: number(parts.next()?.strip_prefix('%')?)?,
        dead: parts.next()? == "1",
        terminal: parts.next()?,
        command: parts.next()?,
        program: Program {
            state: parts.next()?,
            kind: parts.next()?,
            name: parts.next()?,
            message: parts.next()?,
        },
        destroy_unattached: is_on(parts.next()?),
        name: parts.next()?,
        place: Place {
            window: number(parts.next()?)?,
            pane: number(parts.next()?)?,
            name: parts.next()?.chars().take(MAX_NAME).collect(),
        },
    };
    (parts.next()? == ">\n").then_some(pane)
}

/// Four parts: the process and the start of the server, the number of the session and when it
/// was created.
pub(crate) fn key<'a>(
    first: &str,
    parts: &mut impl Iterator<Item = &'a str>,
) -> Option<SessionKey> {
    Some(SessionKey {
        server_pid: number(first)?,
        server_start: number(parts.next()?)?,
        id: number(parts.next()?.strip_prefix('$')?)?,
        created: number(parts.next()?)?,
    })
}

pub(super) fn client<'a>(first: &str, parts: &mut impl Iterator<Item = &'a str>) -> Option<Client> {
    let client = Client {
        server: (number(first)?, number(parts.next()?)?),
        found: ClientFound {
            pid: number(parts.next()?)?,
            session: number(parts.next()?.strip_prefix('$')?)?,
            window: number(parts.next()?.strip_prefix('@')?)?,
            pane: number(parts.next()?.strip_prefix('%')?)?,
        },
    };
    (parts.next()? == "]\n").then_some(client)
}

pub(super) fn server(key: &SessionKey) -> (u32, u64) {
    (key.server_pid, key.server_start)
}

/// Versions before 3.4 write a number. Everything but "off" can end a session.
pub(super) fn is_on(value: &str) -> bool {
    !matches!(value, "0" | "off")
}

/// None: two servers, or two sessions with one number.
pub(super) fn sessions(panes: &[Pane], statuses: &Statuses) -> Option<Vec<Session>> {
    let mut found: BTreeMap<u32, Vec<&Pane>> = BTreeMap::new();
    for pane in panes {
        let same = found.entry(pane.key.id).or_default();
        let is_other = same.first().is_some_and(|first| first.key != pane.key);
        if is_other || server(&pane.key) != server(&panes[0].key) {
            return None;
        }
        same.push(pane);
    }
    let sessions = found.values().map(|panes| session(panes, statuses));
    let mut sessions: Vec<_> = sessions.collect();
    sessions.sort_by_key(|session| (session.key.created, session.key.id));
    Some(sessions)
}

/// `panes` has at least one.
fn session(panes: &[&Pane], statuses: &Statuses) -> Session {
    let first = panes[0];
    let windows: BTreeSet<_> = panes.iter().map(|pane| pane.window).collect();
    let mut known = BTreeSet::new();
    let once = panes.iter().filter(|pane| known.insert(pane.pane));
    let panes = once.map(|pane| {
        let (agent, raw) = statuses.of(pane);
        PaneFound {
            window: pane.window,
            pane: pane.pane,
            place: pane.place.clone(),
            agent,
            raw,
        }
    });
    Session {
        key: first.key,
        name: first.name.chars().take(MAX_NAME).collect(),
        attached: first.attached,
        windows: u32::try_from(windows.len()).unwrap_or(u32::MAX),
        destroy_unattached: first.destroy_unattached,
        panes: panes.collect(),
    }
}
