//! Before and after the data is open. Before that the window shows nothing of it.

use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, SharedString, Window};
use mrx_ssh::HostKeyStore;
use mrx_store::DataFile;

use super::MainWindow;
use super::connections::Side;
use crate::agents::Agents;
use crate::password_clipboard;
use crate::properties::Properties;
use crate::saver::Open;
use crate::start::Start;
use crate::strings;
use crate::tmux::Sessions;
use crate::tree_view::TreeView;
use crate::unlock::{Opened, Unlock};
use crate::workspace::Workspace;

pub(super) enum Stage {
    Starting(Entity<Unlock>),
    Open {
        workspace: Entity<Workspace>,
        /// An error: why the program cannot connect to anything.
        keys: Result<Arc<HostKeyStore>, SharedString>,
        side: Side,
    },
}

impl Stage {
    pub(super) fn start(start: Start, window: &mut Window, cx: &mut Context<MainWindow>) -> Self {
        let Start {
            folder,
            first,
            saver,
            show_copy,
            ..
        } = start;
        let unlock = cx.new(|cx| Unlock::new(folder.clone(), saver, show_copy, window, cx));
        cx.subscribe_in(&unlock, window, move |main, _, opened, window, cx| {
            main.open_data(opened, &folder, window, cx);
        })
        .detach();
        unlock.update(cx, |unlock, cx| unlock.begin(first, window, cx));
        Self::Starting(unlock)
    }

    pub(super) fn workspace(&self) -> Option<&Entity<Workspace>> {
        match self {
            Self::Starting(_) => None,
            Self::Open { workspace, .. } => Some(workspace),
        }
    }

    pub(super) fn tree(&self) -> Option<&Entity<TreeView>> {
        match self {
            Self::Starting(_) => None,
            Self::Open { side, .. } => Some(&side.tree),
        }
    }

    pub(super) fn properties(&self) -> Option<&Entity<Properties>> {
        match self {
            Self::Starting(_) => None,
            Self::Open { side, .. } => Some(&side.properties),
        }
    }

    pub(super) fn sessions(&self) -> Option<&Entity<Sessions>> {
        match self {
            Self::Starting(_) => None,
            Self::Open { side, .. } => Some(&side.sessions),
        }
    }

    pub(super) fn agents(&self) -> Option<&Entity<Agents>> {
        match self {
            Self::Starting(_) => None,
            Self::Open { side, .. } => Some(&side.agents),
        }
    }

    /// Nothing connects without the store.
    pub(super) fn keys(&self) -> Option<&Arc<HostKeyStore>> {
        match self {
            Self::Open { keys: Ok(keys), .. } => Some(keys),
            _ => None,
        }
    }
}

impl MainWindow {
    /// The data of the user is there.
    fn open_data(
        &mut self,
        opened: &Opened,
        folder: &std::path::Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((data, saver, news)) = opened.take() else {
            return;
        };
        let Open {
            note,
            mut document,
            warnings,
            master_password,
        } = *data;
        // From here on the host key store alone has them and saves them.
        let known_hosts = std::mem::take(&mut document.known_hosts);
        let keys = HostKeyStore::new(known_hosts, Arc::new(saver.clone())).map_err(|error| {
            let file = match master_password {
                true => DataFile::Vault,
                false => DataFile::KnownHosts,
            };
            strings::known_hosts_unusable(&error, &folder.join(file.name())).into()
        });
        let clipboard = password_clipboard::of_window(window, cx);
        let workspace = cx.new(|cx| {
            let mut workspace = Workspace::new(
                document,
                warnings,
                master_password,
                saver,
                news,
                clipboard,
                cx,
            );
            workspace.note = note.map(Into::into);
            workspace
        });
        cx.observe_in(&workspace, window, |main, _, window, cx| {
            main.saves_have_changed(window, cx);
            main.sync_sessions(window, cx);
            cx.notify();
        })
        .detach();
        cx.subscribe_in(&workspace, window, |main, _, changed, window, cx| {
            main.master_has_changed(changed, window, cx);
        })
        .detach();
        self.telling.clear_old(cx);
        let side = Side::new(&workspace, window, cx);
        self.stage = Stage::Open {
            workspace,
            keys: keys.map(Arc::new),
            side,
        };
        self.restore_tabs(window, cx);
        self.show_active(window, cx);
        self.return_to_sessions();
        self.sync_sessions(window, cx);
    }
}
