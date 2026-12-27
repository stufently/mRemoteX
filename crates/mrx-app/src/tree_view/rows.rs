//! Which nodes the tree shows, and in what order.

use std::collections::{BTreeSet, HashMap};

use gpui_kit::SharedString;
use gpui_kit::component::tree::TreeItem;
use mrx_core::{NodeId, NodeKind, Tree};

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

/// How many folders, servers and connections of other programs are below the node.
pub fn count_below(tree: &Tree, id: NodeId) -> [usize; 3] {
    let [mut folders, mut servers, mut others] = [0; 3];
    for id in below(tree, id) {
        match tree.get(id).map(|node| &node.kind) {
            Some(NodeKind::Folder) => folders += 1,
            Some(NodeKind::Server { .. }) => servers += 1,
            Some(NodeKind::Foreign { .. }) => others += 1,
            None => {}
        }
    }
    [folders, servers, others]
}

/// Everything below the node.
pub fn below(tree: &Tree, id: NodeId) -> Vec<NodeId> {
    let mut found = tree.children(Some(id)).to_vec();
    let mut next = 0;
    while let Some(&id) = found.get(next) {
        found.extend(tree.children(Some(id)));
        next += 1;
    }
    found
}

pub struct Rows {
    pub items: Vec<TreeItem>,
    /// The library names its rows with texts.
    pub nodes: HashMap<SharedString, NodeId>,
}

impl Rows {
    pub fn new(tree: &Tree, expanded: &[NodeId], found: Option<&Found>) -> Self {
        let open = match found {
            Some(found) => found.open.clone(),
            None => expanded.iter().copied().collect(),
        };
        let mut nodes = HashMap::new();
        let builder = Builder { tree, open, found };
        let items = builder.items(None, false, &mut nodes);
        Self { items, nodes }
    }
}

struct Builder<'a> {
    tree: &'a Tree,
    open: BTreeSet<NodeId>,
    found: Option<&'a Found>,
}

impl Builder<'_> {
    /// `all`: a folder above matches, so everything in it is shown.
    fn items(
        &self,
        parent: Option<NodeId>,
        all: bool,
        nodes: &mut HashMap<SharedString, NodeId>,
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
                NodeKind::Folder | NodeKind::Server { .. } => name,
            };
            let key = SharedString::from(id.to_string());
            nodes.insert(key.clone(), id);
            items.push(
                TreeItem::new(key, label)
                    .folder(node.kind == NodeKind::Folder)
                    .expanded(self.open.contains(&id))
                    .children(self.items(Some(id), all || matches, nodes)),
            );
        }
        items
    }
}

#[cfg(test)]
mod tests {
    use mrx_core::{Command, Document, LoginChange};

    use super::*;

    #[test]
    fn a_foreign_connection_is_counted_apart() {
        let mut document = Document::default();
        let mut run = |command| document.apply(command, LoginChange::Refuse).unwrap();
        let folder = Command::AddFolder {
            parent: None,
            name: "Prod".into(),
        };
        let folder = run(folder);
        let mut add = |name: &str| {
            let (name, host) = (name.to_owned(), name.to_owned());
            let parent = folder;
            run(Command::AddServer { parent, name, host }).unwrap()
        };
        let ids = [folder.unwrap(), add("web"), add("win")];
        let mut nodes = ids.map(|id| document.tree.get(id).unwrap().clone());
        nodes[2].kind = NodeKind::Foreign {
            protocol: "RDP".into(),
            host: String::new(),
        };
        let tree = Tree::from_nodes(nodes).unwrap();
        assert_eq!(count_below(&tree, ids[0]), [0, 1, 1]);
    }
}
