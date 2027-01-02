//! `session.json`: what the window opens again and remembers of sessions. Version 1 has only the
//! tabs and the open folders, and version 2 has no `seen`. `pinned` is there only if something is
//! pinned: programs up to test.22 have version 3, too, and refuse a file with it.

mod convert;

use std::collections::BTreeMap;
use std::io;

use mrx_core::{Account, Agent, NodeId, SavedSession, SavedTab, SeenEnd, SessionState};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::{DataFile, from_json, to_json};
use crate::error::FileError;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SessionJson {
    version: u32,
    tabs: Vec<TabJson>,
    active: Option<usize>,
    expanded: Vec<NodeId>,
    #[serde(default)]
    folders: Vec<FoldersJson>,
    #[serde(default)]
    launch: BTreeMap<AgentJson, String>,
    #[serde(default)]
    clipboard: Vec<AnswerJson>,
    #[serde(default)]
    seen: Vec<SeenJson>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pinned: Vec<PinnedJson>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
enum TabJson {
    Server(NodeId),
    Address {
        host: String,
        port: u16,
        user: String,
    },
    Local(String),
    Tmux {
        server: NodeId,
        pid: u32,
        start: u64,
        id: u32,
        created: u64,
        name: String,
        host: String,
        port: u16,
        user: String,
    },
}

/// Of one server, the last one first.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FoldersJson {
    server: NodeId,
    paths: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum AgentJson {
    Claude,
    Codex,
    Antigravity,
    Qwen,
    OpenCode,
}

/// May this login write to the clipboard?
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnswerJson {
    host: String,
    port: u16,
    user: String,
    allow: bool,
}

/// The last end of an agent that somebody has seen in a pane.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SeenJson {
    server: NodeId,
    pid: u32,
    start: u64,
    pane: u32,
    stamp: String,
}

/// The sessions of one server that stand first, the oldest pin first.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PinnedJson {
    server: NodeId,
    names: Vec<String>,
}

pub fn session_to_json(session: &SessionState) -> io::Result<Zeroizing<Vec<u8>>> {
    to_json(&SessionJson::from(session))
}

/// What is over a limit is cut or left out, so it does not make the file unreadable.
pub fn session_from_json(json: &[u8]) -> Result<SessionState, FileError> {
    Ok(from_json::<SessionJson>(json, DataFile::Session.version())?.into())
}
