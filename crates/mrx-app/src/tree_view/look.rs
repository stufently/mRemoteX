//! How a row looks: what tells a folder, a server and a connection of another program apart.

use gpui_kit::component::{ActiveTheme as _, IconName};
use gpui_kit::{App, Hsla, SharedString};
use mrx_core::{NodeId, NodeKind};

use super::TreeView;
use super::drag::RowKind;
use crate::agents::Mark;
use crate::visible::visible_text;

pub struct Look {
    pub icon: IconName,
    /// For what is dragged over it. A server with sessions is no folder.
    pub kind: RowKind,
    pub name: SharedString,
    /// None: the color of every text.
    pub color: Option<Hsla>,
    /// After the name: what this program cannot open, or that a server says nothing.
    pub caption: Option<SharedString>,
    /// Of the agents that have no row of their own now.
    pub mark: Option<Mark>,
    /// One of them waits for a person.
    pub is_waited_for: bool,
}

impl TreeView {
    /// None: the row is gone.
    pub fn look(&self, id: NodeId, is_open: bool, cx: &App) -> Option<Look> {
        // What the rows were made from.
        let node = self.shown.0.get(id)?;
        let (icon, color, caption) = match &node.kind {
            NodeKind::Folder if is_open => (IconName::FolderOpen, None, None),
            NodeKind::Folder => (IconName::Folder, None, None),
            NodeKind::Server { .. } => {
                let caption = self.branches.get(&id).and_then(|branch| branch.caption);
                (IconName::SquareTerminal, None, caption.map(Into::into))
            }
            NodeKind::Foreign { protocol, .. } => (
                IconName::Network,
                Some(cx.theme().muted_foreground),
                Some(visible_text(protocol).into()),
            ),
        };
        let mark = self.marks.get(&id).copied().map(Mark::of_all);
        let agents = self.agents.read(cx);
        let waiting = match mark {
            Some(_) => agents.waiting_below(Some(id), cx),
            None => Vec::new(),
        };
        let is_waited_for = !waiting.is_empty();
        let places = agents.places(&waiting, cx);
        Some(Look {
            icon,
            kind: match node.kind {
                NodeKind::Folder => RowKind::Folder,
                NodeKind::Server { .. } | NodeKind::Foreign { .. } => RowKind::Server,
            },
            name: visible_text(&node.name).into(),
            color,
            caption,
            mark: mark.map(|mark| mark.with_places(&places)),
            is_waited_for,
        })
    }
}
