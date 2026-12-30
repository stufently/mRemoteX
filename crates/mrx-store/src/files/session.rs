//! `session.json`: what the window opens again and remembers of sessions. Version 1 has only the
//! tabs and the open folders.

mod convert;

use std::collections::BTreeMap;
use std::io;

use mrx_core::{Account, Agent, NodeId, SavedSession, SavedTab, SessionState};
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

pub fn session_to_json(session: &SessionState) -> io::Result<Zeroizing<Vec<u8>>> {
    to_json(&SessionJson::from(session))
}

/// What is over a limit is cut or left out, so it does not make the file unreadable.
pub fn session_from_json(json: &[u8]) -> Result<SessionState, FileError> {
    Ok(from_json::<SessionJson>(json, DataFile::Session.version())?.into())
}

impl From<&SessionState> for SessionJson {
    fn from(session: &SessionState) -> Self {
        let folders = session.folders.iter().map(|(&server, paths)| FoldersJson {
            server,
            paths: paths.clone(),
        });
        let launch = session.launch.iter();
        let answers = session.clipboard.iter().cloned();
        Self {
            version: DataFile::Session.version(),
            tabs: session.tabs.iter().cloned().map(TabJson::from).collect(),
            active: session.active,
            expanded: session.expanded.clone(),
            folders: folders.collect(),
            launch: launch
                .map(|(&agent, command)| (agent.into(), command.clone()))
                .collect(),
            clipboard: answers
                .map(|(Account { host, port, user }, allow)| AnswerJson {
                    host,
                    port,
                    user,
                    allow,
                })
                .collect(),
        }
    }
}

impl From<SessionJson> for SessionState {
    fn from(file: SessionJson) -> Self {
        let folders = file.folders.into_iter();
        let launch = file.launch.into_iter();
        let answers = file.clipboard.into_iter().map(|answer| {
            let AnswerJson {
                host,
                port,
                user,
                allow,
            } = answer;
            (Account { host, port, user }, allow)
        });
        let mut session = Self {
            tabs: file.tabs.into_iter().map(SavedTab::from).collect(),
            active: file.active,
            expanded: file.expanded,
            folders: folders.map(|of| (of.server, of.paths)).collect(),
            launch: launch
                .map(|(agent, command)| (agent.into(), command))
                .collect(),
            clipboard: answers.collect(),
        };
        session.tidy();
        session
    }
}
