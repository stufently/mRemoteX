//! Which nodes the tree shows, and in what order.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use gpui_kit::SharedString;
use gpui_kit::component::tree::TreeItem;
use mrx_agent::{Status, most_important};
use mrx_core::{NodeId, NodeKind, Tree};

use super::agent_row;
use super::branches::{Branch, RowId};
use super::count::below;
use crate::agents::Mark;
use crate::strings;
use crate::visible::visible_text;

/// What a search has found.
pub struct Found {
    matches: BTreeSet<NodeId>,
    /// The folders on the way to the matches.
    above: BTreeSet<NodeId>,
    /// The folders that are open while the search lasts.
    pub open: BTreeSet<NodeId>,
}

impl Found {
    pub fn new(tree: &Tree, query: &str) -> Self {
        let matches: BTreeSet<_> = tree.find(query).into_iter().collect();
        let above: BTreeSet<_> = matches
            .iter()
            .flat_map(|&id| folders_of(tree, id))
            .collect();
        Self {
            matches,
            open: above.clone(),
            above,
        }
    }

    /// The same search after a change of the tree. What the user has opened or closed stays.
    pub fn again(&self, tree: &Tree, query: &str) -> Self {
        let mut found = Self::new(tree, query);
        found.open.retain(|id| !self.above.contains(id));
        found.open.extend(&self.open);
        found
    }
}

/// The folders around the node, the nearest one first.
pub fn folders_of(tree: &Tree, id: NodeId) -> impl Iterator<Item = NodeId> {
    let parent = |id| tree.get(id).and_then(|node| node.parent);
    std::iter::successors(parent(id), move |&id| parent(id))
}

pub struct Rows {
    pub items: Vec<TreeItem>,
    /// The library names its rows with texts.
    pub nodes: HashMap<SharedString, RowId>,
    /// The most important status of the agents that no row under this one shows.
    pub marks: HashMap<NodeId, (Status, bool)>,
}

/// What is under the servers.
#[derive(Clone, Copy)]
pub struct Below<'a> {
    pub branches: &'a BTreeMap<NodeId, Branch>,
    pub folded: &'a BTreeSet<NodeId>,
}

impl Rows {
    pub fn new(tree: &Tree, expanded: &[NodeId], found: Option<&Found>, below: Below<'_>) -> Self {
        let open = match found {
            Some(found) => found.open.clone(),
            None => expanded.iter().copied().collect(),
        };
        let mut nodes = HashMap::new();
        let builder = Builder {
            tree,
            open,
            found,
            below,
        };
        let items = builder.items(None, false, &mut nodes);
        let ids = nodes.values().filter_map(|row| row.only_node());
        let marks = ids.filter_map(|id| Some((id, builder.mark(id)?)));
        Self {
            marks: marks.collect(),
            items,
            nodes,
        }
    }
}

struct Builder<'a> {
    tree: &'a Tree,
    open: BTreeSet<NodeId>,
    found: Option<&'a Found>,
    below: Below<'a>,
}

impl Builder<'_> {
    /// `all`: a folder above matches, so everything in it is shown.
    fn items(
        &self,
        parent: Option<NodeId>,
        all: bool,
        nodes: &mut HashMap<SharedString, RowId>,
    ) -> Vec<TreeItem> {
        let mut items = Vec::new();
        for &id in self.tree.children(parent) {
            let Some(node) = self.tree.get(id) else {
                continue;
            };
            let matches = self.found.is_none_or(|found| found.matches.contains(&id));
            let is_above = self.found.is_some_and(|found| found.above.contains(&id));
            if !(all || matches || is_above) {
                continue;
            }
            let name = visible_text(&node.name);
            // The library gives this to a screen reader. The row itself draws the name.
            let label = match &node.kind {
                NodeKind::Foreign { protocol, .. } => {
                    strings::foreign_row(&name, &visible_text(protocol))
                }
                NodeKind::Server { .. } => match self.branch(id).and_then(|b| b.caption) {
                    Some(caption) => strings::row_with_caption(&name, caption),
                    None => name,
                },
                NodeKind::Folder => name,
            };
            let label = match self.mark(id).map(Mark::of_all) {
                Some(mark) => strings::row_with_caption(&label, &mark.words),
                None => label,
            };
            let key = RowId::Node(id).key();
            nodes.insert(key.clone(), RowId::Node(id));
            let (is_open, children) = match node.kind {
                NodeKind::Server { .. } => {
                    (!self.below.folded.contains(&id), self.sessions(id, nodes))
                }
                NodeKind::Folder | NodeKind::Foreign { .. } => {
                    let inside = self.items(Some(id), all || matches, nodes);
                    (self.open.contains(&id), inside)
                }
            };
            items.push(
                TreeItem::new(key, label)
                    .folder(node.kind == NodeKind::Folder)
                    .expanded(is_open)
                    .children(children),
            );
        }
        items
    }

    fn branch(&self, server: NodeId) -> Option<&Branch> {
        self.below.branches.get(&server)
    }

    /// None: there are no agents under it, or their own rows can be seen.
    fn mark(&self, id: NodeId) -> Option<(Status, bool)> {
        let is_folder = self.tree.get(id)?.kind == NodeKind::Folder;
        match is_folder {
            true if self.open.contains(&id) => None,
            true => {
                let inside = below(self.tree, id).into_iter();
                most_important(inside.filter_map(|id| self.branch(id)?.agents))
            }
            false if self.below.folded.contains(&id) => self.branch(id)?.agents,
            false => self.branch(id)?.without_row,
        }
    }

    fn sessions(&self, server: NodeId, nodes: &mut HashMap<SharedString, RowId>) -> Vec<TreeItem> {
        let sessions = self.branch(server).into_iter().flat_map(|b| &b.sessions);
        let items = sessions.map(|session| {
            let row = RowId::Session(server, session.key);
            nodes.insert(row.key(), row);
            let mark = Mark::of_session(&session.agents).map(|mark| mark.words);
            let captions = mark.into_iter().chain(session.caption.map(Into::into));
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
            TreeItem::new(row.key(), label)
                .expanded(true)
                .children(agents)
        });
        items.collect()
    }
}
