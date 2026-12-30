//! Between the types of the file and those of `mrx-core`.

use super::{Agent, AgentJson, SavedSession, SavedTab, TabJson};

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
