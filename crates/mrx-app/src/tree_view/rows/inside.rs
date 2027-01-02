//! The rows under a server.

use std::collections::HashMap;

use gpui_kit::SharedString;
use gpui_kit::component::tree::TreeItem;
use mrx_core::NodeId;

use super::Builder;
use crate::agents::Mark;
use crate::strings;
use crate::tree_view::branches::RowId;
use crate::tree_view::{agent_row, tab_row};

impl Builder<'_> {
    /// The agents in tabs come first: there are few of them, and the sessions can be many.
    pub(super) fn inside(
        &self,
        server: NodeId,
        nodes: &mut HashMap<SharedString, RowId>,
    ) -> Vec<TreeItem> {
        let tabs = self.branch(server).into_iter().flat_map(|b| &b.tabs);
        let tabs = tabs.map(|tab| {
            let row = RowId::Tab(server, tab.id);
            nodes.insert(row.key(), row);
            TreeItem::new(row.key(), self.spoken(row, tab_row::label(tab)))
        });
        let mut items: Vec<_> = tabs.collect();
        items.extend(self.sessions(server, nodes));
        items
    }

    fn sessions(&self, server: NodeId, nodes: &mut HashMap<SharedString, RowId>) -> Vec<TreeItem> {
        let sessions = self.branch(server).into_iter().flat_map(|b| &b.sessions);
        let items = sessions.map(|session| {
            let row = RowId::Session(server, session.key);
            nodes.insert(row.key(), row);
            let mark = Mark::of_session(&session.agents).map(|mark| mark.words);
            let pinned = session.is_pinned.then_some(strings::PINNED);
            let captions = session.words().into_iter().chain(pinned).map(Into::into);
            let captions = mark.into_iter().chain(captions);
            let label = captions.fold(session.name.clone(), |label, caption| {
                strings::row_with_caption(&label, &caption).into()
            });
            // One agent is in the row of the session.
            let several = session.agents.iter().filter(|_| session.agents.len() > 1);
            let agents = several.map(|agent| {
                let row = RowId::Agent(server, session.key, agent.pane);
                nodes.insert(row.key(), row);
                TreeItem::new(row.key(), agent_row::label(agent))
            });
            let agents: Vec<_> = agents.collect();
            TreeItem::new(row.key(), self.spoken(row, label))
                .expanded(true)
                .children(agents)
        });
        items.collect()
    }
}
