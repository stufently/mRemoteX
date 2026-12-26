//! Where a dragged row goes.

use gpui_kit::Context;
use mrx_core::{NodeId, Tree};

use super::TreeView;
use super::rows::folders_of;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RowKind {
    Folder,
    Server,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Drop {
    Before(NodeId),
    Into(NodeId),
    After(NodeId),
}

impl Drop {
    pub fn row(self) -> NodeId {
        match self {
            Self::Before(id) | Self::Into(id) | Self::After(id) => id,
        }
    }
}

/// `part`: where the pointer is in the row, from 0 at the top to 1 at the bottom.
pub fn drop_target(row: NodeId, kind: RowKind, part: f32) -> Drop {
    let edge = match kind {
        RowKind::Folder => 0.25,
        RowKind::Server => 0.5,
    };
    if part < edge {
        Drop::Before(row)
    } else if part >= 1. - edge {
        Drop::After(row)
    } else {
        Drop::Into(row)
    }
}

/// The new folder and the place in it, counted without the moved node, as the command wants
/// it. None: the node would stay where it is, or go into itself. No target: the end of
/// everything.
pub fn place(tree: &Tree, moved: NodeId, to: Option<Drop>) -> Option<(Option<NodeId>, usize)> {
    let old = tree.get(moved)?.parent;
    let (parent, target) = match to {
        None => (None, None),
        Some(Drop::Into(folder)) => (Some(folder), None),
        Some(Drop::Before(row) | Drop::After(row)) => (tree.get(row)?.parent, Some(row)),
    };
    let into_itself = |folder| folder == moved || folders_of(tree, folder).any(|id| id == moved);
    if parent.is_some_and(into_itself) || target == Some(moved) {
        return None;
    }
    let siblings = tree.children(parent);
    let mut others = siblings.iter().filter(|&&id| id != moved);
    let index = match target {
        // It is in this folder already.
        None if to.is_some() && old == parent => return None,
        None => others.count(),
        Some(target) => {
            let after = matches!(to, Some(Drop::After(_)));
            others.position(|&id| id == target)? + usize::from(after)
        }
    };
    let now = siblings.iter().position(|&id| id == moved);
    (now != Some(index)).then_some((parent, index))
}

impl TreeView {
    /// Every row hears of every move of the pointer. Only a place that takes the moved node is
    /// marked, and a place that does not also ends the mark of another row.
    pub(super) fn point_at(
        &mut self,
        row: NodeId,
        moved: NodeId,
        target: Option<Drop>,
        cx: &mut Context<Self>,
    ) {
        let is_here = self.drop.is_some_and(|drop| drop.row() == row);
        if target.is_none() && !is_here {
            return;
        }
        let tree = &self.workspace.read(cx).document.tree;
        let taken = target.filter(|_| place(tree, moved, target).is_some());
        if self.drop != taken {
            self.drop = taken;
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use mrx_core::{Command, Document, LoginChange};

    use super::*;

    fn add(document: &mut Document, parent: Option<NodeId>, name: &str, folder: bool) -> NodeId {
        let name = name.to_owned();
        let command = match folder {
            true => Command::AddFolder { parent, name },
            false => Command::AddServer {
                parent,
                host: name.clone(),
                name,
            },
        };
        let created = document.apply(command, LoginChange::Refuse);
        created.unwrap().unwrap()
    }

    #[test]
    fn drop_targets() {
        let mut document = Document::default();
        let id = add(&mut document, None, "row", true);
        let folder = |part| drop_target(id, RowKind::Folder, part);
        for (part, target) in [
            (0., Drop::Before(id)),
            (0.24, Drop::Before(id)),
            (0.26, Drop::Into(id)),
            (0.74, Drop::Into(id)),
            (0.76, Drop::After(id)),
            (1., Drop::After(id)),
        ] {
            assert_eq!(folder(part), target, "{part}");
        }
        let server = |part| drop_target(id, RowKind::Server, part);
        assert_eq!(server(0.49), Drop::Before(id));
        assert_eq!(server(0.51), Drop::After(id));
    }

    #[test]
    fn a_place_is_counted_without_the_moved_node() {
        let mut document = Document::default();
        let [a, b, c] = ["a", "b", "c"].map(|name| add(&mut document, None, name, false));
        let folder = add(&mut document, None, "folder", true);
        let inner = add(&mut document, Some(folder), "inner", true);
        let tree = &document.tree;
        for (moved, to, expected) in [
            (a, Some(Drop::After(b)), Some((None, 1))),
            (a, Some(Drop::Before(c)), Some((None, 1))),
            (a, Some(Drop::After(c)), Some((None, 2))),
            (c, Some(Drop::Before(a)), Some((None, 0))),
            (c, Some(Drop::After(a)), Some((None, 1))),
            (a, Some(Drop::Into(folder)), Some((Some(folder), 1))),
            (a, Some(Drop::Before(inner)), Some((Some(folder), 0))),
            (inner, None, Some((None, 4))),
            (a, None, Some((None, 3))),
            // It stays where it is.
            (a, Some(Drop::Before(b)), None),
            (b, Some(Drop::After(a)), None),
            (b, Some(Drop::After(b)), None),
            (folder, None, None),
            (inner, Some(Drop::Into(folder)), None),
            // Into itself.
            (folder, Some(Drop::Into(folder)), None),
            (folder, Some(Drop::Into(inner)), None),
            (folder, Some(Drop::After(inner)), None),
        ] {
            assert_eq!(place(tree, moved, to), expected, "{to:?}");
        }
    }
}
