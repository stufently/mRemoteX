//! `connections.json`: the tree. Children are inside their folder.

mod props;

use std::io;

use mrx_core::{Node, NodeId, NodeKind, Protocol, Tree};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::{VERSION, from_json, to_json};
use crate::error::{FileError, Place};
use props::PropsJson;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ConnectionsJson {
    version: u32,
    nodes: Vec<NodeJson>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NodeJson {
    id: NodeId,
    #[serde(rename = "type")]
    kind: KindJson,
    name: String,
    /// Only for a server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    host: Option<String>,
    #[serde(default)]
    own: PropsJson,
    /// Only for a folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    children: Option<Vec<NodeJson>>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum KindJson {
    Folder,
    Ssh,
}

pub fn connections_to_json(tree: &Tree) -> io::Result<Zeroizing<Vec<u8>>> {
    to_json(&ConnectionsJson::from(tree))
}

pub fn connections_from_json(json: &[u8]) -> Result<Tree, FileError> {
    from_json::<ConnectionsJson>(json)?.try_into()
}

impl From<&Tree> for ConnectionsJson {
    fn from(tree: &Tree) -> Self {
        Self {
            version: VERSION,
            nodes: nodes_in(tree, None),
        }
    }
}

impl TryFrom<ConnectionsJson> for Tree {
    type Error = FileError;

    fn try_from(file: ConnectionsJson) -> Result<Self, FileError> {
        let damaged = FileError::Damaged(Place::Nodes);
        let mut nodes = Vec::new();
        collect(file.nodes, None, &mut nodes).ok_or(damaged)?;
        Self::from_nodes(nodes).map_err(|_| damaged)
    }
}

fn nodes_in(tree: &Tree, parent: Option<NodeId>) -> Vec<NodeJson> {
    let nodes = tree.children(parent).iter().filter_map(|&id| tree.get(id));
    let to_json = |node: &Node| {
        let (kind, host, children) = match &node.kind {
            NodeKind::Folder => (KindJson::Folder, None, Some(nodes_in(tree, Some(node.id)))),
            NodeKind::Server {
                protocol: Protocol::Ssh,
                host,
            } => (KindJson::Ssh, Some(host.clone()), None),
        };
        NodeJson {
            id: node.id,
            kind,
            name: node.name.clone(),
            host,
            own: (&node.own).into(),
            children,
        }
    };
    nodes.map(to_json).collect()
}

/// A folder comes before what is in it. None: a node has what its kind cannot have.
fn collect(from: Vec<NodeJson>, parent: Option<NodeId>, to: &mut Vec<Node>) -> Option<()> {
    for node in from {
        let (kind, children) = match (node.kind, node.host, node.children) {
            (KindJson::Folder, None, children) => (NodeKind::Folder, children),
            (KindJson::Ssh, Some(host), None) => {
                let protocol = Protocol::Ssh;
                (NodeKind::Server { protocol, host }, None)
            }
            _ => return None,
        };
        to.push(Node {
            id: node.id,
            parent,
            name: node.name,
            kind,
            own: node.own.into(),
        });
        collect(children.unwrap_or_default(), Some(node.id), to)?;
    }
    Some(())
}
