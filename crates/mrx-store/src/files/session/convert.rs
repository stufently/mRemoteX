//! Between the types of the file and those of `mrx-core`.

use super::{
    Account, Agent, AgentJson, AnswerJson, DataFile, FoldersJson, PinnedJson, SavedSession,
    SavedTab, SeenEnd, SeenJson, SessionJson, SessionState, TabJson,
};

impl From<&SessionState> for SessionJson {
    fn from(session: &SessionState) -> Self {
        let folders = session.folders.iter().map(|(&server, paths)| FoldersJson {
            server,
            paths: paths.clone(),
        });
        let pinned = session.pinned.iter().map(|(&server, names)| PinnedJson {
            server,
            names: names.clone(),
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
            seen: session.seen.iter().cloned().map(SeenJson::from).collect(),
            pinned: pinned.collect(),
        }
    }
}

impl From<SessionJson> for SessionState {
    fn from(file: SessionJson) -> Self {
        let folders = file.folders.into_iter();
        let pinned = file.pinned.into_iter();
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
            seen: file.seen.into_iter().map(SeenEnd::from).collect(),
            pinned: pinned.map(|of| (of.server, of.names)).collect(),
        };
        session.tidy();
        session
    }
}

impl From<SavedTab> for TabJson {
    fn from(tab: SavedTab) -> Self {
        match tab {
            SavedTab::Server(id) => Self::Server(id),
            SavedTab::Address { host, port, user } => Self::Address { host, port, user },
            SavedTab::Local(shell) => Self::Local(shell),
            SavedTab::Tmux { server, session } => {
                let SavedSession {
                    pid,
                    start,
                    id,
                    created,
                    name,
                    host,
                    port,
                    user,
                } = session;
                Self::Tmux {
                    server,
                    pid,
                    start,
                    id,
                    created,
                    name,
                    host,
                    port,
                    user,
                }
            }
        }
    }
}

impl From<TabJson> for SavedTab {
    fn from(tab: TabJson) -> Self {
        match tab {
            TabJson::Server(id) => Self::Server(id),
            TabJson::Address { host, port, user } => Self::Address { host, port, user },
            TabJson::Local(shell) => Self::Local(shell),
            TabJson::Tmux {
                server,
                pid,
                start,
                id,
                created,
                name,
                host,
                port,
                user,
            } => Self::Tmux {
                server,
                session: SavedSession {
                    pid,
                    start,
                    id,
                    created,
                    name,
                    host,
                    port,
                    user,
                },
            },
        }
    }
}

impl From<Agent> for AgentJson {
    fn from(agent: Agent) -> Self {
        match agent {
            Agent::Claude => Self::Claude,
            Agent::Codex => Self::Codex,
            Agent::Antigravity => Self::Antigravity,
            Agent::Qwen => Self::Qwen,
            Agent::OpenCode => Self::OpenCode,
        }
    }
}

impl From<AgentJson> for Agent {
    fn from(agent: AgentJson) -> Self {
        match agent {
            AgentJson::Claude => Self::Claude,
            AgentJson::Codex => Self::Codex,
            AgentJson::Antigravity => Self::Antigravity,
            AgentJson::Qwen => Self::Qwen,
            AgentJson::OpenCode => Self::OpenCode,
        }
    }
}

impl From<SeenEnd> for SeenJson {
    fn from(end: SeenEnd) -> Self {
        let SeenEnd {
            server,
            pid,
            start,
            pane,
            stamp,
        } = end;
        Self {
            server,
            pid,
            start,
            pane,
            stamp,
        }
    }
}

impl From<SeenJson> for SeenEnd {
    fn from(end: SeenJson) -> Self {
        let SeenJson {
            server,
            pid,
            start,
            pane,
            stamp,
        } = end;
        Self {
            server,
            pid,
            start,
            pane,
            stamp,
        }
    }
}
