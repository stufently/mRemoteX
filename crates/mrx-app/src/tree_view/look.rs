//! How a row looks: what tells a folder, a server and a connection of another program apart.

use gpui_kit::component::{ActiveTheme as _, IconName};
use gpui_kit::{App, Hsla, SharedString};
use mrx_core::{NodeId, NodeKind};

use super::TreeView;
use crate::visible::visible_text;

pub struct Look {
    pub icon: IconName,
    pub name: SharedString,
    /// None: the color of every text.
    pub color: Option<Hsla>,
    /// After the name: what this program cannot open.
    pub caption: Option<SharedString>,
}

impl TreeView {
    /// None: the row is gone.
    pub fn look(&self, id: NodeId, is_open: bool, cx: &App) -> Option<Look> {
        // What the rows were made from.
        let node = self.shown.0.get(id)?;
        let (icon, color, caption) = match &node.kind {
            NodeKind::Folder if is_open => (IconName::FolderOpen, None, None),
            NodeKind::Folder => (IconName::Folder, None, None),
            NodeKind::Server { .. } => (IconName::SquareTerminal, None, None),
            NodeKind::Foreign { protocol, .. } => (
                IconName::Network,
                Some(cx.theme().muted_foreground),
                Some(visible_text(protocol).into()),
            ),
        };
        Some(Look {
            icon,
            name: visible_text(&node.name).into(),
            color,
            caption,
        })
    }
}
