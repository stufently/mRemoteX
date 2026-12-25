//! `connections.json`: the tree. Children are inside their folder.

use std::io;
use std::path::PathBuf;

use mrx_core::{AuthKind, Node, NodeId, NodeKind, Props, Protocol, SecretId, SecretSource, Tree};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::{VERSION, from_json, to_json};
use crate::error::{FileError, Place};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConnectionsJson {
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

/// No field: the value is inherited.
#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct PropsJson {
    #[serde(skip_serializing_if = "Option::is_none")]
    port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    user: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    auth: Option<AuthJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    key_files: Option<Vec<PathBuf>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    password: Option<SecretJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    passphrase: Option<SecretJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    login_command: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    keepalive_secs: Option<u32>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum AuthJson {
    Password,
    KeyFile,
}

/// `"ask"` or `{"saved": "<id>"}`. The secret itself is in another file.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum SecretJson {
    Ask,
    Saved(SecretId),
}

pub fn connections_to_json(tree: &Tree) -> io::Result<Zeroizing<Vec<u8>>> {
    to_json(&ConnectionsJson {
        version: VERSION,
        nodes: nodes_in(tree, None),
    })
}

pub fn connections_from_json(json: &[u8]) -> Result<Tree, FileError> {
    let file: ConnectionsJson = from_json(json)?;
    let damaged = FileError::Damaged(Place::Nodes);
    let mut nodes = Vec::new();
    collect(file.nodes, None, &mut nodes).ok_or(damaged)?;
    Tree::from_nodes(nodes).map_err(|_| damaged)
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

impl From<&Props> for PropsJson {
    fn from(own: &Props) -> Self {
        Self {
            port: own.port,
            user: own.user.clone(),
            auth: own.auth.map(|auth| match auth {
                AuthKind::Password => AuthJson::Password,
                AuthKind::KeyFile => AuthJson::KeyFile,
            }),
            key_files: own.key_files.clone(),
            password: own.password.map(SecretJson::from),
            passphrase: own.passphrase.map(SecretJson::from),
            login_command: own.login_command.clone(),
            keepalive_secs: own.keepalive_secs,
        }
    }
}

impl From<PropsJson> for Props {
    fn from(own: PropsJson) -> Self {
        Self {
            port: own.port,
            user: own.user,
            auth: own.auth.map(|auth| match auth {
                AuthJson::Password => AuthKind::Password,
                AuthJson::KeyFile => AuthKind::KeyFile,
            }),
            key_files: own.key_files,
            password: own.password.map(SecretSource::from),
            passphrase: own.passphrase.map(SecretSource::from),
            login_command: own.login_command,
            keepalive_secs: own.keepalive_secs,
        }
    }
}

impl From<SecretSource> for SecretJson {
    fn from(source: SecretSource) -> Self {
        match source {
            SecretSource::Ask => Self::Ask,
            SecretSource::Saved(id) => Self::Saved(id),
        }
    }
}

impl From<SecretJson> for SecretSource {
    fn from(source: SecretJson) -> Self {
        match source {
            SecretJson::Ask => Self::Ask,
            SecretJson::Saved(id) => Self::Saved(id),
        }
    }
}
