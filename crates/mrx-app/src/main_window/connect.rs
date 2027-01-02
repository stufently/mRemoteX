//! Connecting to a server of the tree, and again in a tab that is there already.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{Context, Window};
use mrx_core::{AuthKind, Document, NodeId, NodeKind, SavedTab, Secret};
use mrx_ssh::{AuthMethod, Begin, ConnectRequest, HostId, PtySize};
use mrx_store::DoubleClick;
use mrx_term::GridSize;

use super::MainWindow;
use super::quick::{Place, timeouts};
use super::tmux::Begins;
use crate::login_target::Target;
use crate::session_tab::{Login, Origin, TabState};
use crate::visible::visible_text;
use crate::{settings, strings};

/// Why nothing can connect to a server.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConnectProblem {
    /// Somebody has deleted it.
    Gone,
    NoUser,
    NoKeyFile,
}

/// What the document says about this server now. A saved password that is lost is asked for.
pub fn request_for(
    document: &Document,
    id: NodeId,
    size: PtySize,
) -> Result<ConnectRequest, ConnectProblem> {
    let node = document.tree.get(id).ok_or(ConnectProblem::Gone)?;
    let NodeKind::Server { host, .. } = &node.kind else {
        return Err(ConnectProblem::Gone);
    };
    let settings = document.tree.resolve(id).ok_or(ConnectProblem::Gone)?;
    let saved = |secret| match secret {
        Secret::Saved(id) => document.secrets.get(id).cloned(),
        Secret::Ask => None,
    };
    let auth = match settings.auth.value {
        AuthKind::Password => AuthMethod::Password(saved(settings.password.value)),
        AuthKind::KeyFile if settings.key_files.value.is_empty() => {
            return Err(ConnectProblem::NoKeyFile);
        }
        AuthKind::KeyFile => AuthMethod::KeyFiles {
            paths: settings.key_files.value,
            passphrase: saved(settings.passphrase.value),
        },
    };
    let silence = settings.keepalive_secs.value;
    Ok(ConnectRequest {
        host: host.clone(),
        port: settings.port.value,
        user: settings.user.value.ok_or(ConnectProblem::NoUser)?,
        auth,
        size,
        timeouts: timeouts(),
        keepalive: (silence > 0).then(|| Duration::from_secs(silence.into())),
        begin: Begin::Shell,
    })
}

pub(super) fn pty_size(size: GridSize) -> PtySize {
    PtySize {
        cols: size.cols,
        rows: size.rows,
    }
}

impl MainWindow {
    /// A double click in the tree. Every time in a new tab. A tab that waits after the login shows
    /// the sessions of the server first.
    pub(super) fn open_server(&mut self, id: NodeId, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        // The window shows the reason all the time.
        if self.stage.keys().is_none() {
            return;
        }
        let again = move |main: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            main.open_server(id, window, cx);
        };
        if self.finish_typing_for(id, again, window, cx) {
            return;
        }
        match self.prepare(id, self.grid, cx) {
            Ok((origin, mut request, login)) => {
                if settings::current(cx).double_click == DoubleClick::Sessions {
                    request.begin = Begin::Wait;
                }
                let tab = self.add_tab(origin, window, cx);
                self.start_session(tab, request, login, window, cx);
                self.show_new_tab(window, cx);
            }
            Err(problem) => self.problem = Some(self.explain(problem, cx).into()),
        }
    }

    /// The user wants a session in a tab that has none.
    pub(super) fn reconnect(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.iter().find(|tab| tab.id == id) else {
            return;
        };
        if tab.is_local() {
            // Without a key of a server, so before the store of the keys counts.
            self.start_shell(id, window, cx);
            return;
        }
        if !tab.can_connect() || self.stage.keys().is_none() {
            return;
        }
        let is_creating = tab.is_creating();
        let (saved, size, key_file) = (
            tab.origin.saved.clone(),
            tab.measure().1,
            tab.key_file.clone(),
        );
        let again = move |main: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            main.reconnect(id, window, cx);
        };
        if let SavedTab::Server(server) | SavedTab::Tmux { server, .. } = saved
            && self.finish_typing_for(server, again, window, cx)
        {
            return;
        }
        match saved {
            SavedTab::Server(server) if is_creating => {
                self.go_on_creating(id, server, window, cx);
            }
            SavedTab::Server(server) => match self.prepare(server, size, cx) {
                Ok((origin, request, login)) => {
                    if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
                        tab.origin = origin;
                    }
                    self.start_session(id, request, login, window, cx);
                }
                Err(problem) => {
                    let reason = self.explain(problem, cx).into();
                    if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
                        tab.state = TabState::Ended(reason);
                    }
                }
            },
            SavedTab::Address { host, port, user } => {
                self.ask_quick(Place::Tab(id), (host, port, user), key_file, window, cx);
            }
            SavedTab::Tmux { server, session } => {
                self.connect_tmux(id, server, Some(&session), Begins::ByPerson, window, cx);
            }
            SavedTab::Local(_) => {}
        }
        cx.notify();
    }

    /// What is missing is in the properties, and the text says so.
    pub(super) fn explain(
        &mut self,
        problem: ConnectProblem,
        cx: &mut Context<Self>,
    ) -> &'static str {
        match problem {
            ConnectProblem::Gone => {}
            ConnectProblem::NoUser | ConnectProblem::NoKeyFile => self.show_properties(cx),
        }
        strings::connect_problem(problem)
    }

    pub(super) fn prepare(
        &mut self,
        id: NodeId,
        size: GridSize,
        cx: &Context<Self>,
    ) -> Result<(Origin, ConnectRequest, Login), ConnectProblem> {
        let workspace = self.stage.workspace().ok_or(ConnectProblem::Gone)?;
        let document = &workspace.read(cx).document;
        let mut request = request_for(document, id, pty_size(size))?;
        request.timeouts.tcp = settings::connect_limit(cx);
        let settings = document.tree.resolve(id);
        let command = settings.and_then(|settings| settings.login_command.value);
        let origin = server_origin(document, id).ok_or(ConnectProblem::Gone)?;
        let verdict = self.logins.refusals.verdict_for(id, document);
        let target = Target::of(document, id);
        let prompt = self.logins.prompt(request.user.clone(), target, verdict);
        let login = Login {
            prompt: Arc::new(prompt),
            command,
            to_tree: false,
        };
        Ok((origin, request, login))
    }
}

/// None: there is no such server.
pub(super) fn server_origin(document: &Document, id: NodeId) -> Option<Origin> {
    let target = Target::of(document, id)?;
    Some(Origin {
        saved: SavedTab::Server(id),
        name: visible_text(&document.tree.get(id)?.name),
        host: Some(HostId::new(&target.host, target.port)),
    })
}

#[cfg(test)]
mod tests;
