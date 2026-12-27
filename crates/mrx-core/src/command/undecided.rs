//! What is left to do after an import: the program that a file comes from can keep its keys in
//! another place.

use std::collections::BTreeSet;

use super::Before;
use crate::origin::Origin;
use crate::props::{AuthKind, Props};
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
    /// `file`: the origins of all that was in the list. `after` is the tree right after the
    /// import.
    pub fn undecided(&self, file: &BTreeSet<Origin>, after: &Tree) -> Undecided {
        let mut found = Undecided::default();
        let top = after.children(None).iter();
        for id in top.flat_map(|&top| after.branch(top)) {
            let is_new = self.tree.get(id).is_none();
            match after
                .get(id)
                .filter(|_| is_new)
                .map(|node| place(after, file, node))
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

/// Upwards as long as the folders are in the file, too: one of the user or out of another file can
/// have other servers.
fn place(tree: &Tree, file: &BTreeSet<Origin>, node: &Node) -> Place {
    if !matches!(node.kind, NodeKind::Server { .. }) {
        return Place::Decided;
    }
    let mut place = Place::Alone;
    let mut below = &node.own;
    // As in `Tree::resolve`: the nearest one hides those above.
    let mut auth = below.auth;
    for folder in tree.path(node.id).skip(1) {
        let origin = folder.origin.as_ref();
        if !origin.is_some_and(|origin| file.contains(origin)) {
            break;
        }
        if is_decided(auth, below) {
            return Place::Decided;
        }
        below = &folder.own;
        auth = auth.or(below.auth);
        place = Place::Folder(folder.id);
    }
    match place {
        Place::Alone if is_decided(auth, below) => Place::Decided,
        place => place,
    }
}

/// The key of a folder above would not get here. A node that only wants some key takes it.
/// `auth`: how a server below this node logs in, as far as is known here.
fn is_decided(auth: Option<AuthKind>, own: &Props) -> bool {
    auth == Some(AuthKind::Password) || own.key_files.is_some()
}
