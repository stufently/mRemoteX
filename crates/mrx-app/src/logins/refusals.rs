//! Saved passwords that a server has refused. Nothing sends them again without a person.

use std::collections::BTreeMap;

use mrx_core::{Account, Document, NodeId, Secret};
use mrx_tmux::queue::Queue;

use crate::login_target::Target;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Who {
    Tab(u64),
    /// The connection only for the sessions.
    Own(u64),
}

#[derive(Default)]
pub struct Refusals {
    pub queue: Queue<Who, Account>,
    /// What would have been sent to the servers with a login since the start.
    saved: BTreeMap<NodeId, (Account, Secret)>,
    own: BTreeMap<NodeId, u64>,
    last_own: u64,
}

impl Refusals {
    /// A login to this server of the tree begins.
    pub fn started(&mut self, who: Who, server: NodeId, document: &Document) {
        if let Some((account, secret)) = login_of(document, server) {
            self.queue.started(who, account.clone());
            self.saved.insert(server, (account, secret));
        }
    }

    /// The number of a new connection only for the sessions.
    pub fn start_own(&mut self, server: NodeId, document: &Document) -> u64 {
        self.last_own += 1;
        self.own.insert(server, self.last_own);
        self.started(Who::Own(self.last_own), server, document);
        self.last_own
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

    /// The document has changed: another password deserves another try.
    pub fn follow(&mut self, document: &Document) {
        let queue = &mut self.queue;
        self.saved.retain(|server, known| {
            let Some(now) = login_of(document, *server) else {
                return false;
            };
            if now.1 != known.1 {
                queue.saved_changed(now.0.clone());
            }
            *known = now;
            true
        });
    }
}

fn login_of(document: &Document, server: NodeId) -> Option<(Account, Secret)> {
    let account = Target::of(document, server)?.account();
    Some((account, document.tree.resolve(server)?.password.value))
}
