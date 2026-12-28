//! Tabs with sessions of tmux.

use gpui_kit::{Context, Window};
use mrx_core::{NodeId, SavedSession, SavedTab};
use mrx_ssh::HostId;

use super::MainWindow;
use crate::session_tab::Origin;
use crate::visible::visible_text;

impl MainWindow {
    /// A double click on a session.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the tree shows no sessions yet")
    )]
    pub(super) fn open_session(
        &mut self,
        server: NodeId,
        session: SavedSession,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.add_tab(origin(server, session), window, cx);
        self.show_new_tab(window, cx);
    }
}

fn origin(server: NodeId, session: SavedSession) -> Origin {
    Origin {
        name: visible_text(&session.name),
        host: Some(HostId::new(&session.host, session.port)),
        saved: SavedTab::Tmux { server, session },
    }
}
