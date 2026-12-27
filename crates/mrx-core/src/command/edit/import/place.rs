//! What becomes of each node of the list, before anything is added.

use super::Row;
use crate::tree::{MAX_DEPTH, NodeId, NodeKind, Tree};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Place {
    /// In the tree. It stays there.
    Known(NodeId),
    /// How deep it will be: a folder can have moved, so the list does not tell.
    New {
        depth: usize,
    },
    TooDeep,
    /// A new folder that is left out, because nothing new comes into it.
    Empty,
}

pub(super) fn places(
    rows: &[Row],
    known: &[Option<NodeId>],
    tree: &Tree,
    skip_empty_folders: bool,
) -> Vec<Place> {
    let mut places: Vec<Place> = Vec::with_capacity(rows.len());
    for (row, known) in rows.iter().zip(known) {
        let above = match row.parent.map(|parent| places[parent]) {
            None => Some(0),
            Some(Place::Known(id)) => {
                Some(folder_at(tree, id).map_or(0, |folder| tree.depth(folder)))
            }
            Some(Place::New { depth }) => Some(depth),
            Some(Place::TooDeep | Place::Empty) => None,
        };
        places.push(match (known, above) {
            (Some(id), _) => Place::Known(*id),
            (None, Some(above)) if above < MAX_DEPTH => Place::New { depth: above + 1 },
            (None, _) => Place::TooDeep,
        });
    }
    leave_out_empty(rows, &mut places, skip_empty_folders);
    places
}

/// From the end: what is in a folder comes after it. Without `all`, a folder that is empty
/// in the list stays, and one whose nodes are only too deep.
fn leave_out_empty(rows: &[Row], places: &mut [Place], all: bool) {
    let mut is_needed = vec![!all; rows.len()];
    for (row, place) in rows.iter().zip(&*places) {
        if let Some(parent) = row.parent
            && *place != Place::TooDeep
        {
            is_needed[parent] = false;
        }
    }
    for (number, row) in rows.iter().enumerate().rev() {
        if !matches!(places[number], Place::New { .. }) {
            continue;
        }
        if row.kind == NodeKind::Folder && !is_needed[number] {
            places[number] = Place::Empty;
        } else if let Some(parent) = row.parent {
            is_needed[parent] = true;
        }
    }
}

/// The node, or the folder around it: what is a folder in the file now can be a server in
/// the tree. None: the top.
pub(super) fn folder_at(tree: &Tree, id: NodeId) -> Option<NodeId> {
    let node = tree.get(id)?;
    match node.kind {
        NodeKind::Folder => Some(id),
        NodeKind::Server { .. } | NodeKind::Foreign { .. } => node.parent,
    }
}
