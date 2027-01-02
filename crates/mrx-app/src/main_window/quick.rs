//! A connection to an address that is not in the tree. It asks for the login every time.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{Context, Window};
use mrx_core::{
    AuthKind, Command, CommandError, DEFAULT_KEEPALIVE_SECS, LoginChange, Props, SavedTab,
    parse_address,
};
use mrx_ssh::{Begin, ConnectRequest, HostId, Timeouts};

use super::MainWindow;
use super::connect::{pty_size, server_origin};
use crate::connect_form::Connect;
use crate::logins::Verdict;
use crate::quick_connect::{self, Chosen, Known};
use crate::session_tab::{Login, Origin};
use crate::visible::visible_text;
use crate::{settings, strings};

/// As the servers of the tree have it by default.
const KEEPALIVE: Duration = Duration::from_secs(DEFAULT_KEEPALIVE_SECS as u64);

/// Where the session goes.
#[derive(Clone, Copy)]
pub(super) enum Place {
    /// So many new tabs.
    New(usize),
    Tab(u64),
}

/// The host, the port and the user.
type Address = (String, u16, String);

/// A test has a server that says nothing, and a busy computer can need minutes for it.
pub(super) fn timeouts() -> Timeouts {
    let mut limits = Timeouts::default();
    if cfg!(test) {
        limits.handshake *= 100;
    }
    limits
}

impl MainWindow {
    pub(super) fn quick_connect(
        &mut self,
        connect: &Connect,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.notify();
        // The window shows the reason all the time. The line stays as it is.
        if self.stage.keys().is_none() {
            return;
        }
        match parse_address(&connect.address) {
            Ok(address) => {
                (self.problem, self.address_problem) = (None, None);
                let address = (address.host, address.port, address.user.unwrap_or_default());
                self.ask_quick(Place::New(connect.count), address, None, window, cx);
            }
            Err(error) => self.address_problem = Some(strings::address_error(error).into()),
        }
    }

    pub(super) fn ask_quick(
        &mut self,
        place: Place,
        (host, port, user): Address,
        key_file: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let known = Known {
            address: strings::address(&HostId::new(&host, port)),
            user,
            key_file,
        };
        let main = cx.weak_entity();
        quick_connect::open(known, window, cx, move |chosen, window, cx| {
            let _ = main.update(cx, |main, cx| {
                main.start_quick(place, &host, port, &chosen, window, cx);
            });
        });
    }

    fn start_quick(
        &mut self,
        place: Place,
        host: &str,
        port: u16,
        chosen: &Chosen,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let origin = || Origin {
            saved: SavedTab::Address {
                host: host.to_owned(),
                port,
                user: chosen.user.clone(),
            },
            name: visible_text(host),
            host: Some(HostId::new(host, port)),
        };
        let tabs = match place {
            Place::New(count) => (0..count)
                .map(|_| self.add_tab(origin(), window, cx))
                .collect(),
            Place::Tab(id) => vec![id],
        };
        for (index, id) in tabs.into_iter().enumerate() {
            let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
                continue;
            };
            tab.origin = origin();
            tab.key_file.clone_from(&chosen.key_file);
            let request = ConnectRequest {
                host: host.to_owned(),
                port,
                user: chosen.user.clone(),
                auth: chosen.auth(),
                size: pty_size(tab.measure().1),
                timeouts: Timeouts {
                    tcp: settings::connect_limit(cx),
                    ..timeouts()
                },
                keepalive: Some(KEEPALIVE),
                begin: Begin::Shell,
            };
            let user = chosen.user.clone();
            let prompt = self.logins.prompt(user, None, Verdict::default());
            let login = Login {
                prompt: Arc::new(prompt),
                command: None,
                // Ten tabs are still one server.
                to_tree: chosen.to_tree && index == 0,
            };
            self.start_session(id, request, login, window, cx);
        }
        if let Place::New(_) = place {
            self.close_quick_line(window, cx);
            self.show_new_tab(window, cx);
        }
    }

    /// After the login. The password is not part of it.
    pub(super) fn save_to_tree(&mut self, id: u64, cx: &mut Context<Self>) {
        let workspace = self.stage.workspace().cloned();
        let tab = self.tabs.iter_mut().find(|tab| tab.id == id);
        let (Some(workspace), Some(tab)) = (workspace, tab) else {
            return;
        };
        let SavedTab::Address { host, port, user } = tab.origin.saved.clone() else {
            return;
        };
        let props = Props {
            port: Some(port),
            user: Some(user),
            auth: Some(match tab.key_file {
                Some(_) => AuthKind::KeyFile,
                None => AuthKind::Password,
            }),
            key_files: tab.key_file.clone().map(|key_file| vec![key_file]),
            ..Props::default()
        };
        let added = workspace.update(cx, |workspace, cx| {
            let add = Command::AddServer {
                parent: None,
                name: host.clone(),
                host,
            };
            let id = workspace.run(add, LoginChange::Refuse, cx)?;
            let id = id.ok_or(CommandError::NoSuchNode)?;
            // The user has just logged in with this key.
            let set = Command::SetProps { id, props };
            workspace.run(set, LoginChange::Allow, cx)?;
            Ok(server_origin(&workspace.document, id))
        });
        match added {
            Ok(origin) => {
                if let Some(origin) = origin {
                    tab.origin = origin;
                }
                self.remember_tabs(cx);
            }
            Err(error) => {
                let reason = strings::command_failed(&error);
                self.problem = Some(strings::not_in_tree(&reason).into());
            }
        }
    }
}
