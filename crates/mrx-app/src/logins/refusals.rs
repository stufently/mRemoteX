//! Saved passwords that a server has refused. Nothing sends them again without a person.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mrx_core::{Account, Document, NodeId, Secret};
use mrx_tmux::queue::Queue;
use mrx_tmux::retry::Failure;
use secrecy::{ExposeSecret as _, SecretString};

use crate::login_target::Target;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Who {
    Tab(u64),
    /// The connection only for the sessions.
    Own(u64),
}

/// What the server says to the saved password of one login. The login notes it here, on a thread
/// of its own, so it is not lost with the tab or the connection.
#[derive(Clone, Default)]
pub struct Verdict(Arc<Notes>);

#[derive(Default)]
struct Notes {
    refused: AtomicBool,
    /// Another login has been refused with the same password.
    forbidden: AtomicBool,
}

impl Verdict {
    pub fn refused(&self) {
        self.0.refused.store(true, Ordering::Relaxed);
    }

    /// The login asks this before it sends the password.
    pub fn may_send_saved(&self) -> bool {
        !self.0.forbidden.load(Ordering::Relaxed)
    }
}

/// A login that has a saved password. No `Debug`.
struct Sent {
    who: Who,
    account: Account,
    password: SecretString,
    verdict: Verdict,
}

#[derive(Default)]
pub struct Refusals {
    /// Ask `may_send_saved` here and not there: the queue does not know the passwords.
    pub queue: Queue<Who, Account>,
    /// Until nobody is left who could say something about it.
    sent: Vec<Sent>,
    /// Kept until the program ends: somebody can save the same one again. No `Debug`.
    refused: Vec<(Account, SecretString)>,
    own: BTreeMap<NodeId, u64>,
    last_own: u64,
    /// They must not connect without a person any more, and do not know it yet.
    stopped: Vec<Who>,
}

impl Refusals {
    /// A login to this server of the tree begins.
    pub fn started(&mut self, who: Who, server: NodeId, document: &Document, verdict: Verdict) {
        let Some(target) = Target::of(document, server) else {
            return;
        };
        let account = target.account();
        self.queue.started(who, account.clone());
        if let Some(password) = saved_password(document, server) {
            self.sent.push(Sent {
                who,
                account,
                password: password.clone(),
                verdict,
            });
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
        let mut refused = Vec::new();
        self.sent.retain_mut(|sent| {
            // First: nobody can note anything after that.
            let is_over = Arc::get_mut(&mut sent.verdict.0).is_some();
            if sent.verdict.0.refused.swap(false, Ordering::Relaxed) {
                refused.push((sent.who, sent.account.clone(), sent.password.clone()));
            }
            !is_over
        });
        for (who, account, password) in refused {
            let same = self
                .sent
                .iter()
                .filter(|sent| sent.account == account && is_same(&sent.password, &password));
            same.for_each(|sent| sent.verdict.0.forbidden.store(true, Ordering::Relaxed));
            // Otherwise another one was saved during the login.
            if is_saved(document, &account, &password) {
                self.stopped.extend(self.queue.saved_refused(who));
            }
            let mut known = self.refused.iter();
            if !known.any(|(of, old)| *of == account && is_same(old, &password)) {
                self.refused.push((account, password));
            }
        }
        for (account, _) in &self.refused {
            if !self.queue.may_send_saved(account) && self.may_send_saved(account, document) {
                self.queue.saved_changed(account.clone());
            }
        }
    }

    /// Not while any server with this login still has a password that was refused: several can
    /// have the same one, each for itself or from a folder.
    pub fn may_send_saved(&self, account: &Account, document: &Document) -> bool {
        let mut refused = self.refused.iter().filter(|(of, _)| of == account);
        !refused.any(|(_, password)| is_saved(document, account, password))
    }

    #[cfg(test)]
    pub fn verdict(&self, who: Who) -> Verdict {
        let mut sent = self.sent.iter();
        sent.find(|sent| sent.who == who).unwrap().verdict.clone()
    }
}

fn is_same(one: &SecretString, other: &SecretString) -> bool {
    one.expose_secret() == other.expose_secret()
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
