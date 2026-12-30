//! What is known of the agent in one terminal.

use mrx_core::Agent;

use super::{ProgramEvent, Report, agent, parse};
use crate::{Raw, Source, Status};

/// Codex asks its first questions, such as the one about the trust in a folder, under this path.
const STARTUP: &str = "startup";
/// Of these questions. The oldest of too many goes.
const MAX_STARTUP: usize = 64;

/// The last report of the agent itself and those about its start. What else it tells of its parts
/// does not count: only a person who is asked matters there.
#[derive(Default)]
pub struct Records {
    root: Option<Record>,
    /// The last one is the newest.
    startup: Vec<(String, Record)>,
}

struct Record {
    status: Status,
    app: Option<String>,
    message: Option<String>,
}

impl Records {
    /// Whether this says something about the agent: then `raw` has a new report, even if it is
    /// the same as before, or None because the agent is gone.
    pub fn apply(&mut self, event: ProgramEvent) -> bool {
        let report = match event {
            ProgramEvent::Prompt => return self.clear(),
            ProgramEvent::ScreenLeft => return self.stays_after_its_end() && self.clear(),
            ProgramEvent::Report(report) => parse(&report),
        };
        let Some(Report {
            id,
            status,
            app,
            message,
        }) = report
        else {
            return false;
        };
        let record = status.map(|status| Record {
            status,
            app,
            message,
        });
        match (id, record) {
            (None, None) => self.clear(),
            (None, Some(record)) => {
                self.leave_others(&record);
                self.root = Some(record);
                true
            }
            (Some(id), record) if is_at_or_under(&id, STARTUP) => self.start(id, record),
            (Some(_), _) => false,
        }
    }

    /// The agent is gone. Gives whether something was known of it.
    pub fn clear(&mut self) -> bool {
        let last = std::mem::take(self);
        last.root.is_some() || !last.startup.is_empty()
    }

    /// Qwen Code clears nothing at its exit if its last turn was done or failed, but it leaves the
    /// alternate screen then. One that lives does so only for an editor, and reports again after it.
    fn stays_after_its_end(&self) -> bool {
        self.root.as_ref().is_some_and(|root| {
            root.app.as_deref().and_then(agent) == Some(Agent::Qwen)
                && matches!(root.status, Status::Done | Status::Error)
        })
    }

    /// The report that counts now, if it is of an agent of version 1. A question at the start comes
    /// before what the agent says of itself.
    pub fn raw(&self) -> Option<(Agent, Raw)> {
        let question = self.startup.iter().rev().find(|(id, it)| asks(id, it));
        let (id, record) = match question {
            Some((id, record)) => (Some(id.as_str()), record),
            None => (None, self.root.as_ref()?),
        };
        let raw = Raw {
            source: Source::Tab,
            status: record.status,
            maybe: false,
            stamp: None,
            message: record.message.clone(),
        };
        Some((agent(self.app(id, record)?)?, raw))
    }

    fn start(&mut self, id: String, record: Option<Record>) -> bool {
        let is_clear = record.is_none();
        let mut counts = false;
        self.startup.retain(|(other, record)| {
            let goes = *other == id || is_clear && is_at_or_under(other, &id);
            counts |= goes && asks(other, record);
            !goes
        });
        if let Some(record) = record {
            counts |= self.leave_others(&record) || asks(&id, &record);
            if self.startup.len() == MAX_STARTUP {
                self.startup.remove(0);
            }
            self.startup.push((id, record));
        }
        counts
    }

    /// Another program can come without a word from the last one, which was killed. Gives whether
    /// that one goes.
    fn leave_others(&mut self, new: &Record) -> bool {
        let is_other = |old: &Record| old.app.is_some() && new.app.is_some() && old.app != new.app;
        let count = self.startup.len();
        self.startup.retain(|(_, record)| !is_other(record));
        self.root.take_if(|root| is_other(root)).is_some() || self.startup.len() < count
    }

    /// A part without a name is of the program that it belongs to.
    fn app<'a>(&'a self, id: Option<&str>, record: &'a Record) -> Option<&'a str> {
        let mut path = id;
        let mut app = record.app.as_deref();
        while let (None, Some(id)) = (app, path) {
            path = id.rsplit_once('/').map(|(parent, _)| parent);
            let parent = match path {
                Some(path) => self.startup.iter().find(|(id, _)| id == path),
                None => return self.root.as_ref()?.app.as_deref(),
            };
            app = parent.and_then(|(_, record)| record.app.as_deref());
        }
        app
    }
}

fn is_at_or_under(id: &str, path: &str) -> bool {
    let rest = id.strip_prefix(path);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

fn asks(id: &str, record: &Record) -> bool {
    id != STARTUP && matches!(record.status, Status::NeedsInput(_))
}
