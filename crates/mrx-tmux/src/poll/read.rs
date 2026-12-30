//! The answer to a poll. A part that does not fit makes all of it worthless: half of an
//! answer would look like sessions that have ended.

use super::panes::{Client, Pane, client, is_on, pane, server, sessions};
use super::status::Statuses;
use super::{Found, PollProblem};
use crate::mark::{line, number};
use crate::trouble::{Trouble, trouble};
use crate::{Mark, Version};

#[derive(Default)]
struct Answer<'a> {
    version: Option<Version>,
    panes: Vec<Pane<'a>>,
    panes_status: Option<u32>,
    clients: Vec<Client>,
    clients_status: Option<u32>,
    exit_unattached: Option<&'a str>,
    statuses: Statuses,
    server_now: Option<u64>,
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
    let errors = String::from_utf8_lossy(stderr);
    answer.found(mark.errors(&errors, "P").and_then(trouble))
}

impl<'a> Answer<'a> {
    fn take(&mut self, part: &'a str, parts: &mut impl Iterator<Item = &'a str>) -> Option<()> {
        if let Some(first) = part.strip_prefix('<') {
            self.panes.push(pane(first, parts)?);
        } else if let Some(first) = part.strip_prefix('[') {
            self.clients.push(client(first, parts)?);
        } else if let Some(text) = line(part, "V") {
            once(&mut self.version, Version::read(text)?)?;
        } else if let Some(text) = line(part, "P") {
            once(&mut self.panes_status, number(text)?)?;
        } else if let Some(text) = line(part, "C") {
            once(&mut self.clients_status, number(text)?)?;
        } else if let Some(text) = line(part, "A") {
            self.statuses.hook(text);
        } else if let Some(text) = line(part, "F") {
            self.statuses.behind(text);
        } else if let Some(text) = line(part, "T") {
            // No reason to lose the sessions if there is no time.
            once(&mut self.server_now, number(text).unwrap_or_default())?;
        } else {
            once(&mut self.exit_unattached, line(part, "X")?)?;
        }
        Some(())
    }

    /// `trouble` is that of the call for the panes.
    fn found(self, trouble: Option<Trouble>) -> Result<Found, PollProblem> {
        let garbled = PollProblem::Garbled;
        let version = self.version.ok_or(garbled)?;
        let exit_unattached = match self.exit_unattached.ok_or(garbled)? {
            "" => None,
            value => Some(is_on(value)),
        };
        if self.panes_status.ok_or(garbled)? != 0 {
            match trouble {
                Some(Trouble::Nothing) if self.panes.is_empty() => {}
                Some(Trouble::NotAllowed) => return Err(PollProblem::NotAllowed),
                _ => return Err(garbled),
            }
        }
        let sessions = sessions(&self.panes, &self.statuses).ok_or(garbled)?;
        let server = sessions.first().map(|session| server(&session.key));
        // tmux may have started anew between the two calls.
        let known = self.clients_status.ok_or(garbled)? == 0
            && self.clients.iter().all(|c| Some(c.server) == server);
        let clients = self.clients.iter().map(|c| c.found);
        Ok(Found {
            version,
            clients: known.then(|| clients.collect()),
            sessions,
            exit_unattached,
            server_now: self.server_now.ok_or(garbled)?,
        })
    }
}

/// None: it has come before.
fn once<T>(place: &mut Option<T>, value: T) -> Option<()> {
    place.replace(value).is_none().then_some(())
}
