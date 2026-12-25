//! `session.json`: what the window opens again.

use std::io;

use mrx_core::{NodeId, SavedTab, SessionState};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::{VERSION, from_json, to_json};
use crate::error::FileError;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionJson {
    version: u32,
    tabs: Vec<TabJson>,
    active: Option<usize>,
    expanded: Vec<NodeId>,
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
}

pub fn session_to_json(session: &SessionState) -> io::Result<Zeroizing<Vec<u8>>> {
    to_json(&SessionJson {
        version: VERSION,
        tabs: session.tabs.iter().cloned().map(TabJson::from).collect(),
        active: session.active,
        expanded: session.expanded.clone(),
    })
}

pub fn session_from_json(json: &[u8]) -> Result<SessionState, FileError> {
    let file: SessionJson = from_json(json)?;
    Ok(SessionState {
        tabs: file.tabs.into_iter().map(SavedTab::from).collect(),
        active: file.active,
        expanded: file.expanded,
    })
}

impl From<SavedTab> for TabJson {
    fn from(tab: SavedTab) -> Self {
        match tab {
            SavedTab::Server(id) => Self::Server(id),
            SavedTab::Address { host, port, user } => Self::Address { host, port, user },
            SavedTab::Local(shell) => Self::Local(shell),
        }
    }
}

impl From<TabJson> for SavedTab {
    fn from(tab: TabJson) -> Self {
        match tab {
            TabJson::Server(id) => Self::Server(id),
            TabJson::Address { host, port, user } => Self::Address { host, port, user },
            TabJson::Local(shell) => Self::Local(shell),
        }
    }
}
