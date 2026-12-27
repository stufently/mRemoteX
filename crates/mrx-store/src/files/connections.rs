//! `connections.json`: the tree. Children are inside their folder.

mod props;

use std::io;

use mrx_core::{Node, NodeId, NodeKind, Origin, OriginSource, Protocol, Tree};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::{DataFile, from_json, to_json};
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
    /// Only for a foreign connection, such as "RDP".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    protocol: Option<String>,
    name: String,
    /// Not for a folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    host: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    origin: Option<OriginJson>,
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
    Foreign,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OriginJson {
    from: SourceJson,
    key: String,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
enum SourceJson {
    #[serde(rename = "mremoteng")]
    MremoteNg,
    #[serde(rename = "ssh_config")]
    SshConfig,
}

pub fn connections_to_json(tree: &Tree) -> io::Result<Zeroizing<Vec<u8>>> {
    to_json(&ConnectionsJson::from(tree))
}

pub fn connections_from_json(json: &[u8]) -> Result<Tree, FileError> {
    from_json::<ConnectionsJson>(json, DataFile::Connections.version())?.try_into()
}

impl From<&Tree> for ConnectionsJson {
    fn from(tree: &Tree) -> Self {
        Self {
            version: DataFile::Connections.version(),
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
        let (kind, protocol, host) = match &node.kind {
            NodeKind::Folder => (KindJson::Folder, None, None),
            NodeKind::Server {
                protocol: Protocol::Ssh,
                host,
            } => (KindJson::Ssh, None, Some(host.clone())),
            NodeKind::Foreign { protocol, host } => {
                let protocol = Some(protocol.clone());
                (KindJson::Foreign, protocol, Some(host.clone()))
            }
        };
        let is_folder = node.kind == NodeKind::Folder;
        NodeJson {
            id: node.id,
            kind,
            protocol,
            name: node.name.clone(),
            host,
            description: node.description.clone(),
            origin: node.origin.clone().map(OriginJson::from),
            own: (&node.own).into(),
            children: is_folder.then(|| nodes_in(tree, Some(node.id))),
        }
    };
    nodes.map(to_json).collect()
}

/// A folder comes before what is in it. None: a node has what its kind cannot have.
fn collect(from: Vec<NodeJson>, parent: Option<NodeId>, to: &mut Vec<Node>) -> Option<()> {
    for node in from {
        let kind = match (node.kind, node.protocol, node.host) {
            (KindJson::Folder, None, None) => NodeKind::Folder,
            (KindJson::Ssh, None, Some(host)) => {
                let protocol = Protocol::Ssh;
                NodeKind::Server { protocol, host }
            }
            (KindJson::Foreign, Some(protocol), Some(host)) => NodeKind::Foreign { protocol, host },
            _ => return None,
        };
        if kind != NodeKind::Folder && node.children.is_some() {
            return None;
        }
        to.push(Node {
            id: node.id,
            parent,
            name: node.name,
            kind,
            description: node.description,
            origin: node.origin.map(Origin::from),
            own: node.own.into(),
        });
        collect(node.children.unwrap_or_default(), Some(node.id), to)?;
    }
    Some(())
}

impl From<Origin> for OriginJson {
    fn from(origin: Origin) -> Self {
        let from = match origin.source {
            OriginSource::MremoteNg => SourceJson::MremoteNg,
            OriginSource::SshConfig => SourceJson::SshConfig,
        };
        let key = origin.key;
        Self { from, key }
    }
}

impl From<OriginJson> for Origin {
    fn from(origin: OriginJson) -> Self {
        let source = match origin.from {
            SourceJson::MremoteNg => OriginSource::MremoteNg,
            SourceJson::SshConfig => OriginSource::SshConfig,
        };
        let key = origin.key;
        Self { source, key }
    }
}
