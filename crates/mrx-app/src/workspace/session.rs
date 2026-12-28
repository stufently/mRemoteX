//! What the window remembers for the next start. It is no data that anybody could lose: nobody
//! waits for these saves, and a failed one is not shown.

use std::time::Duration;

use gpui_kit::{Context, Task};
use mrx_core::{Agent, Document, NodeId, SavedTab, SessionState};

use super::Workspace;

/// How long after a change it is saved. More changes can come in this time.
const DELAY: Duration = Duration::from_secs(1);

pub(super) struct Session {
    /// What was sent last. None: that was not saved.
    sent: Option<SessionState>,
    timer: Option<Task<()>>,
}

impl Session {
    pub(super) fn new(state: &SessionState) -> Self {
        Self {
            sent: Some(state.clone()),
            timer: None,
        }
    }
}

impl Workspace {
    /// The folders that are open in the tree.
    pub fn set_expanded(&mut self, folders: Vec<NodeId>, cx: &mut Context<Self>) {
        self.document.session.expanded = folders;
        self.save_session_soon(cx);
        cx.notify();
    }

    /// The tabs of the window. It cannot open those of tmux yet, so they stay as they were, after
    /// the others.
    pub fn set_tabs(
        &mut self,
        mut tabs: Vec<SavedTab>,
        active: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        let session = &mut self.document.session;
        let is_closed = |tab: &SavedTab| matches!(tab, SavedTab::Tmux { .. });
        tabs.extend(session.tabs.drain(..).filter(is_closed));
        (session.tabs, session.active) = (tabs, active);
        self.save_session_soon(cx);
    }

    /// A session was created in this folder of the server.
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing creates a session yet"))]
    pub fn remember_folder(&mut self, server: NodeId, path: String, cx: &mut Context<Self>) {
        self.document.session.remember_folder(server, path);
        self.save_session_soon(cx);
    }

    /// None: the default command again.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the settings do not have it yet")
    )]
    pub fn set_launch(&mut self, agent: Agent, command: Option<String>, cx: &mut Context<Self>) {
        self.document.session.set_launch(agent, command);
        self.save_session_soon(cx);
    }

    fn save_session_soon(&mut self, cx: &mut Context<Self>) {
        if self.session.timer.is_some()
            || self.session.sent.as_ref() == Some(&self.document.session)
        {
            return;
        }
        self.session.timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DELAY).await;
            let _ = this.update(cx, |this, cx| {
                this.session.timer = None;
                this.save_session(cx);
            });
        }));
    }

    /// Without a delay, for the end. Does nothing if nothing has changed.
    pub fn save_session(&mut self, cx: &mut Context<Self>) {
        let session = self.document.session.clone();
        if self.session.sent.as_ref() == Some(&session) {
            return;
        }
        self.session.sent = Some(session.clone());
        let saved = self.saver.save_session(session.clone());
        cx.spawn(async move |this, cx| {
            if saved.await != Ok(true) {
                let _ = this.update(cx, |this, _| {
                    // The next change or the end tries again.
                    this.session.sent.take_if(|sent| *sent == session);
                });
            }
        })
        .detach();
    }

    /// After an answer about a save: forgets the folders and servers that somebody has deleted.
    /// Until the tree is on the disk without them they can come back, now or at the next start.
    pub(super) fn forget_deleted(&mut self, cx: &mut Context<Self>) {
        if self.unsaved.is_none() && self.done == self.sent {
            retain_known(&mut self.document);
            self.save_session_soon(cx);
        }
    }
}

pub(super) fn retain_known(document: &mut Document) {
    let (tree, session) = (&document.tree, &mut document.session);
    session.expanded.retain(|id| tree.get(*id).is_some());
    session.folders.retain(|id, _| tree.get(*id).is_some());
}
