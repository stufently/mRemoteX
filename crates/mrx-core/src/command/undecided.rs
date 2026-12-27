//! What is left to do after an import: the program that a file comes from can keep its keys in
//! another place.

use super::Before;
use crate::origin::Origin;
use crate::tree::{Node, NodeId, NodeKind, Tree};

/// New servers without a word about their login. The key of a folder would be theirs.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Undecided {
    /// The highest imported folder around them, wherever it is now, and how many of them are
    /// in it. In the order of the window.
    pub folders: Vec<(NodeId, usize)>,
    /// How many are in no imported folder.
    pub alone: usize,
}

impl Before {
    /// `after` is the tree right after the import.
    pub fn undecided(&self, after: &Tree) -> Undecided {
        let mut found = Undecided::default();
        let top = after.children(None).iter();
        for id in top.flat_map(|&top| after.branch(top)) {
            let is_new = self.tree.get(id).is_none();
            match after
                .get(id)
                .filter(|_| is_new)
                .map(|node| place(after, node))
            {
                Some(Place::Folder(folder)) => {
                    // Another folder can be between two servers of this one.
                    match found.folders.iter_mut().rfind(|(id, _)| *id == folder) {
                        Some((_, servers)) => *servers += 1,
                        None => found.folders.push((folder, 1)),
                    }
                }
                Some(Place::Alone) => found.alone += 1,
                Some(Place::Decided) | None => {}
            }
        }
        found
    }
}

enum Place {
    Folder(NodeId),
    Alone,
    /// It is no server, or something nearer than the folder says how it logs in.
    Decided,
}

/// Upwards as long as the folders come from the same program: one of the user around them can
/// have other servers, too.
fn place(tree: &Tree, node: &Node) -> Place {
    let is_server = matches!(node.kind, NodeKind::Server { .. });
    let Some(origin) = node.origin.as_ref().filter(|_| is_server) else {
        return Place::Decided;
    };
    let mut place = Place::Alone;
    let mut below = &node.own;
    for folder in tree.path(node.id).skip(1) {
        let is_imported = |it: &Origin| it.source == origin.source;
        if !folder.origin.as_ref().is_some_and(is_imported) {
            break;
        }
        if below.auth.is_some() || below.key_files.is_some() {
            return Place::Decided;
        }
        below = &folder.own;
        place = Place::Folder(folder.id);
    }
    match place {
        Place::Alone if node.own.auth.is_some() => Place::Decided,
        place => place,
    }
}
