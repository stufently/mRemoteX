//! Saved passwords that a server has refused. Nothing sends them again without a person.

mod verdict;

use std::collections::BTreeMap;

use mrx_core::{Account, Document, NodeId, Secret};
use mrx_tmux::queue::Queue;
use mrx_tmux::retry::Failure;
use secrecy::SecretString;

use crate::login_target::Target;
pub use verdict::Verdict;
use verdict::{Known, is_same};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Who {
    Tab(u64),
    /// The connection only for the sessions.
    Own(u64),
}

#[derive(Default)]
pub struct Refusals {
    /// Ask `may_send_saved` here and not there: the queue does not know the passwords.
    pub queue: Queue<Who, Account>,
    /// Until nobody is left who could say something about it.
    sent: Vec<(Who, Verdict)>,
    known: Known,
    own: BTreeMap<NodeId, u64>,
    last_own: u64,
    /// They must not connect without a person any more, and do not know it yet.
    stopped: Vec<Who>,
}

impl Refusals {
    /// For a login to this server of the tree, with the password that it has now. Whoever may not
    /// send a refused one asks `may_send_saved` after this: only so no refusal comes in between.
    pub fn verdict_for(&self, server: NodeId, document: &Document) -> Verdict {
        let target = Target::of(document, server);
        let saved = target.zip(saved_password(document, server));
        saved.map_or_else(Verdict::default, |(target, password)| {
            self.known.verdict(target.account(), password.clone())
        })
    }

    /// The login with this verdict begins.
    pub fn started(&mut self, who: Who, server: NodeId, document: &Document, verdict: Verdict) {
        let Some(target) = Target::of(document, server) else {
            return;
        };
        self.queue.started(who, target.account());
        if verdict.saved().is_some() {
            self.sent.push((who, verdict));
        }
    }

    /// A login has failed, or a connection is lost.
    pub fn failed(&mut self, who: Who, kind: Failure) {
        self.stopped.extend(self.queue.failed(who, kind));
    }

    pub fn is_stopped(&self, who: Who) -> bool {
        self.stopped.contains(&who)
    }

    /// Tell each of them.
    pub fn take_stopped(&mut self) -> Vec<Who> {
        std::mem::take(&mut self.stopped)
    }

    /// The number of a new connection only for the sessions. It waits for its turn.
    pub fn want_own(&mut self, server: NodeId, account: Account) -> u64 {
        self.last_own += 1;
        if let Some(former) = self.own.insert(server, self.last_own) {
            self.queue.drop(Who::Own(former));
        }
        self.queue.want(Who::Own(self.last_own), account);
        self.last_own
    }

    pub fn server_of_own(&self, number: u64) -> Option<NodeId> {
        let mut own = self.own.iter();
        own.find(|(_, own)| **own == number)
            .map(|(server, _)| *server)
    }

    /// Call it when they can have gone: `now` gives the present one of a server.
    pub fn drop_own(&mut self, now: impl Fn(NodeId) -> Option<u64>) {
        let queue = &mut self.queue;
        self.own.retain(|server, number| {
            let stays = now(*server) == Some(*number);
            if !stays {
                queue.drop(Who::Own(*number));
            }
            stays
        });
    }

    /// Reads what the logins have noted. Call it before one is dropped, before anything that
    /// counts on the refusals, and after a change of the document.
    pub fn follow(&mut self, document: &Document) {
        let mut news = Vec::new();
        self.sent.retain_mut(|(who, verdict)| {
            // First: nobody can note anything after that.
            let is_over = verdict.is_over();
            if verdict.take_news() {
                news.push((*who, verdict.clone()));
            }
            !is_over
        });
        for (who, verdict) in news {
            // Otherwise another one was saved during the login.
            if let Some((account, password)) = verdict.saved()
                && is_saved(document, account, password)
            {
                self.stopped.extend(self.queue.saved_refused(who));
            }
        }
        for account in self.known.accounts() {
            if !self.queue.may_send_saved(&account) && self.may_send_saved(&account, document) {
                self.queue.saved_changed(account);
            }
        }
    }

    /// Not while any server with this login still has a password that was refused: several can
    /// have the same one, each for itself or from a folder.
    pub fn may_send_saved(&self, account: &Account, document: &Document) -> bool {
        let known = &self.known;
        !known.any(account, |password| is_saved(document, account, password))
    }

    #[cfg(test)]
    pub fn verdict(&self, who: Who) -> Verdict {
        let mut sent = self.sent.iter();
        sent.find(|(of, _)| *of == who).unwrap().1.clone()
    }
}

/// Whether a server with this login has this password now.
fn is_saved(document: &Document, account: &Account, password: &SecretString) -> bool {
    document.tree.nodes().any(|node| {
        saved_password(document, node.id).is_some_and(|saved| is_same(saved, password))
            && Target::of(document, node.id).is_some_and(|target| target.account() == *account)
    })
}

/// Its own or that of a folder.
fn saved_password(document: &Document, server: NodeId) -> Option<&SecretString> {
    match document.tree.resolve(server)?.password.value {
        Secret::Saved(id) => document.secrets.get(id),
        Secret::Ask => None,
    }
}

#[cfg(test)]
mod tests;
