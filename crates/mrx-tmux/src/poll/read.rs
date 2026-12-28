//! The answer to a poll. A part that does not fit makes all of it worthless: half of an
//! answer would look like sessions that have ended.

use std::collections::{BTreeMap, BTreeSet};

use super::{Found, MAX_NAME, PollProblem, Session};
use crate::mark::{line, number};
use crate::trouble::{Trouble, trouble};
use crate::{Mark, SessionKey, Version};

/// One line for each pane.
struct Pane<'a> {
    key: SessionKey,
    attached: u32,
    window: u32,
    destroy_unattached: bool,
    name: &'a str,
}

struct Client {
    server: (u32, u64),
    pid: u32,
    session: u32,
}

#[derive(Default)]
struct Answer<'a> {
    version: Option<Version>,
    panes: Vec<Pane<'a>>,
    panes_status: Option<u32>,
    clients: Vec<Client>,
    clients_status: Option<u32>,
    exit_unattached: Option<&'a str>,
}

pub fn read(mark: &Mark, stdout: &[u8], stderr: &[u8]) -> Result<Found, PollProblem> {
    let text = String::from_utf8_lossy(stdout);
    let mut parts = mark.parts(&text).ok_or(PollProblem::Garbled)?;
    let mut answer = Answer::default();
    loop {
        // Without the last part the answer was cut.
        let part = parts.next().ok_or(PollProblem::Garbled)?;
        if part.starts_with("END\n") {
            break;
        }
        if part == "NOTMUX\n" {
            return Err(PollProblem::NoTmux);
        }
        answer.take(part, &mut parts).ok_or(PollProblem::Garbled)?;
        if answer
            .version
            .is_some_and(|version| !version.is_supported())
        {
            return Err(PollProblem::TooOld);
        }
    }
    answer.found(stderr)
}

impl<'a> Answer<'a> {
    fn take(&mut self, part: &'a str, parts: &mut impl Iterator<Item = &'a str>) -> Option<()> {
        if let Some(first) = part.strip_prefix('<') {
            self.panes.push(pane(first, parts)?);
        } else if let Some(first) = part.strip_prefix('[') {
            self.clients.push(client(first, parts)?);
        } else if let Some(text) = line(part, "V") {
            self.version = Some(Version::read(text)?);
        } else if let Some(text) = line(part, "P") {
            self.panes_status = Some(number(text)?);
        } else if let Some(text) = line(part, "C") {
            self.clients_status = Some(number(text)?);
        } else {
            self.exit_unattached = Some(line(part, "X")?);
        }
        Some(())
    }

    fn found(self, stderr: &[u8]) -> Result<Found, PollProblem> {
        let garbled = PollProblem::Garbled;
        let version = self.version.ok_or(garbled)?;
        let exit_unattached = match self.exit_unattached.ok_or(garbled)? {
            "" => None,
            value => Some(is_on(value)),
        };
        if self.panes_status.ok_or(garbled)? != 0 {
            match trouble(stderr) {
                Some(Trouble::Nothing) if self.panes.is_empty() => {}
                Some(Trouble::NotAllowed) => return Err(PollProblem::NotAllowed),
                _ => return Err(garbled),
            }
        }
        let sessions = sessions(&self.panes).ok_or(garbled)?;
        let server = sessions.first().map(|session| server(&session.key));
        // tmux may have started anew between the two calls.
        let known = self.clients_status.ok_or(garbled)? == 0
            && self.clients.iter().all(|c| Some(c.server) == server);
        let clients = self.clients.iter().map(|c| (c.pid, c.session));
        Ok(Found {
            version,
            clients: known.then(|| clients.collect()),
            sessions,
            exit_unattached,
        })
    }
}

fn pane<'a>(first: &str, parts: &mut impl Iterator<Item = &'a str>) -> Option<Pane<'a>> {
    let key = key(first, parts)?;
    let attached = number(parts.next()?)?;
    let window = number(parts.next()?.strip_prefix('@')?)?;
    number::<u32>(parts.next()?.strip_prefix('%')?)?;
    let destroy_unattached = is_on(parts.next()?);
    let name = parts.next()?;
    (parts.next()? == ">\n").then_some(Pane {
        key,
        attached,
        window,
        destroy_unattached,
        name,
    })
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

fn client<'a>(first: &str, parts: &mut impl Iterator<Item = &'a str>) -> Option<Client> {
    let client = Client {
        server: (number(first)?, number(parts.next()?)?),
        pid: number(parts.next()?)?,
        session: number(parts.next()?.strip_prefix('$')?)?,
    };
    (parts.next()? == "]\n").then_some(client)
}

fn server(key: &SessionKey) -> (u32, u64) {
    (key.server_pid, key.server_start)
}

/// Versions before 3.4 write a number. Everything but "off" can end a session.
fn is_on(value: &str) -> bool {
    !matches!(value, "0" | "off")
}

/// None: two servers, or two sessions with one number.
fn sessions(panes: &[Pane]) -> Option<Vec<Session>> {
    let mut found: BTreeMap<u32, (&Pane, BTreeSet<u32>)> = BTreeMap::new();
    for pane in panes {
        let (first, windows) = found
            .entry(pane.key.id)
            .or_insert_with(|| (pane, BTreeSet::new()));
        if first.key != pane.key || server(&pane.key) != server(&panes[0].key) {
            return None;
        }
        windows.insert(pane.window);
    }
    let mut sessions: Vec<_> = found
        .into_values()
        .map(|(pane, windows)| Session {
            key: pane.key,
            name: pane.name.chars().take(MAX_NAME).collect(),
            attached: pane.attached,
            windows: u32::try_from(windows.len()).unwrap_or(u32::MAX),
            destroy_unattached: pane.destroy_unattached,
        })
        .collect();
    sessions.sort_by_key(|session| (session.key.created, session.key.id));
    Some(sessions)
}
