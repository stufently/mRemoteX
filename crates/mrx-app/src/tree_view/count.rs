//! What is in a folder.

use mrx_core::{NodeId, NodeKind, Tree};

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
