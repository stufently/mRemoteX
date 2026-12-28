//! Questions about host keys: from the sessions to the window.

mod dialog;
mod prompt;

use std::collections::VecDeque;

use mrx_ssh::{HostId, HostKeyQuestion};
use tokio::sync::oneshot;

pub use dialog::open as open_dialog;
pub use prompt::{Asked, WindowPrompt};

/// What the user has to see about the key of a server.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Notice {
    Unknown {
        host: HostId,
        algorithm: String,
        fingerprint: String,
    },
    Changed {
        host: HostId,
        old: String,
        new: String,
    },
    /// The user wants to trust the new key.
    Replace {
        host: HostId,
        old: String,
        new: String,
    },
}

struct Entry {
    id: u64,
    notice: Notice,
    /// Never empty.
    sources: Vec<Source>,
}

/// Who has brought a notice.
struct Source {
    /// A tab that connects without a person: the notice waits until it is on the screen. None: a
    /// person has.
    from: Option<u64>,
    /// The session that waits. Only a question of a session has one.
    answer: Option<oneshot::Sender<bool>>,
}

/// Notices in the order of their arrival. The window shows one of them.
#[derive(Default)]
pub struct Notices {
    entries: VecDeque<Entry>,
    next_id: u64,
}

impl Notices {
    /// Sessions that ask about the same key of the same server share a notice. For `from` see
    /// `Source`.
    pub fn ask(&mut self, asked: Asked, from: Option<u64>) {
        let HostKeyQuestion {
            host,
            algorithm,
            fingerprint,
        } = asked.question;
        let notice = Notice::Unknown {
            host,
            algorithm,
            fingerprint,
        };
        self.add(notice, from, Some(asked.answer));
    }

    pub fn changed(&mut self, host: HostId, old: String, new: String, from: Option<u64>) {
        self.add(Notice::Changed { host, old, new }, from, None);
    }

    pub fn replace(&mut self, host: HostId, old: String, new: String) {
        self.add(Notice::Replace { host, old, new }, None, None);
    }

    /// The server has shown its trusted key again, so there is nothing to replace.
    pub fn drop_replace(&mut self, server: &HostId) {
        self.entries.retain(
            |entry| !matches!(&entry.notice, Notice::Replace { host, .. } if host == server),
        );
    }

    /// The tab is closed.
    pub fn forget(&mut self, tab: u64) {
        self.keep(|source| source.from != Some(tab));
    }

    /// Removes the other sources, and the notices that have none left.
    fn keep(&mut self, is_kept: impl Fn(&Source) -> bool) {
        self.entries.retain_mut(|entry| {
            entry.sources.retain(&is_kept);
            !entry.sources.is_empty()
        });
    }

    fn add(&mut self, notice: Notice, from: Option<u64>, answer: Option<oneshot::Sender<bool>>) {
        let source = Source { from, answer };
        let mut entries = self.entries.iter_mut();
        if let Some(same) = entries.find(|entry| entry.notice == notice) {
            return same.sources.push(source);
        }
        self.next_id += 1;
        self.entries.push_back(Entry {
            id: self.next_id,
            notice,
            sources: vec![source],
        });
    }

    /// Answers the sessions of this notice, and only them, and removes it.
    pub fn resolve(&mut self, id: u64, agreed: bool) -> Option<Notice> {
        let index = self.entries.iter().position(|entry| entry.id == id)?;
        let entry = self.entries.remove(index)?;
        for answer in entry.sources.into_iter().filter_map(|source| source.answer) {
            // The session may be gone by now.
            let _ = answer.send(agreed);
        }
        Some(entry.notice)
    }

    /// Removes the questions that no session waits for any more.
    pub fn drop_abandoned(&mut self) {
        self.keep(|source| {
            let answer = source.answer.as_ref();
            answer.is_none_or(|answer| !answer.is_closed())
        });
    }

    pub fn has_questions(&self) -> bool {
        self.sources().any(|source| source.answer.is_some())
    }

    fn sources(&self) -> impl Iterator<Item = &Source> {
        self.entries.iter().flat_map(|entry| &entry.sources)
    }

    /// Whether a session of this tab waits for an answer without a person.
    pub fn asks(&self, tab: u64) -> bool {
        self.sources()
            .any(|source| source.answer.is_some() && source.from == Some(tab))
    }

    pub fn has(&self, id: u64) -> bool {
        self.entries.iter().any(|entry| entry.id == id)
    }

    /// The first one that may be shown while this tab is on the screen.
    pub fn next(&self, on_screen: Option<u64>) -> Option<(u64, &Notice)> {
        let may_show = |source: &Source| source.from.is_none() || source.from == on_screen;
        let mut entries = self.entries.iter();
        let next = entries.find(|entry| entry.sources.iter().any(may_show))?;
        Some((next.id, &next.notice))
    }
}

#[cfg(test)]
mod tests;
