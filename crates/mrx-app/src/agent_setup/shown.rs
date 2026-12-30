//! What was found, what the person has chosen of it, and what follows from that.

use std::collections::BTreeSet;

use mrx_agent_setup::edit::Setup;
use mrx_agent_setup::find::{Content, FileFound, Found, ScriptFound};
use mrx_agent_setup::write::{HookScript, Step};
use mrx_agent_setup::{Goal, Row, State, rows};
use mrx_core::Agent;

pub const AGENTS: [Agent; 5] = [
    Agent::Claude,
    Agent::Codex,
    Agent::Antigravity,
    Agent::Qwen,
    Agent::OpenCode,
];

/// A file with settings. The path is as the server has it.
pub type Key = (Agent, String);

/// The answer of one search. It has the settings of the person: never keep it longer than the window.
pub struct Shown {
    pub found: Found,
    pub goal: Goal,
    /// Files that stay as they are, although something could be done.
    pub left_out: BTreeSet<Key>,
}

/// Everything that the button does.
pub struct Work {
    pub steps: Vec<Step>,
    pub hook: HookScript,
    /// These leave no state on the panes.
    pub forget: Vec<Agent>,
    pub chosen: Vec<Key>,
    /// Of the steps, in their order.
    pub places: Vec<Key>,
}

impl Work {
    pub fn files(&self) -> usize {
        self.steps.len() + usize::from(self.hook != HookScript::Keep)
    }
}

pub fn key(row: &Row) -> Key {
    (row.agent, row.path.clone())
}

/// The entries are there, but not our script.
fn needs_script(row: &Row) -> bool {
    let is_old = matches!(
        row.state,
        State::Known {
            setup: Setup::NeedsUpdate,
            ..
        }
    );
    is_old && !row.has_step()
}

impl Shown {
    /// `typed`: agents whose folder the person has named.
    pub fn rows(&self, typed: &BTreeSet<Agent>) -> Vec<Row> {
        let mut rows = rows(&self.found, self.goal);
        rows.retain(|row| {
            let is_there = row.program.is_some() || typed.contains(&row.agent);
            // An agent can go and leave its settings. Then its entries can still be removed.
            let is_left = row.has_step() || matches!(row.state, State::Refused(_));
            is_there || (self.goal == Goal::Remove && is_left)
        });
        rows
    }

    /// Whether there is something to choose.
    pub fn can_choose(&self, row: &Row) -> bool {
        row.has_step() || (self.goal == Goal::SetUp && needs_script(row))
    }

    pub fn is_chosen(&self, row: &Row) -> bool {
        self.can_choose(row) && !self.left_out.contains(&key(row))
    }

    pub fn work(&self, typed: &BTreeSet<Agent>) -> Work {
        let mut rows = self.rows(typed);
        rows.retain(|row| self.is_chosen(row));
        let chosen: Vec<_> = rows.iter().map(key).collect();
        let places = rows.iter().filter(|row| row.has_step()).map(key).collect();
        let steps: Vec<_> = rows.into_iter().filter_map(Row::into_step).collect();
        let hook = match self.goal {
            Goal::SetUp if chosen.is_empty() => HookScript::Keep,
            goal => HookScript::of(&self.found, &steps, goal),
        };
        let forget = match (self.goal, hook) {
            (Goal::SetUp, _) => Vec::new(),
            (Goal::Remove, HookScript::Remove) => AGENTS.to_vec(),
            // One with another folder still has entries there.
            (Goal::Remove, _) => {
                let rest = rows_with_entries(&self.found);
                let has_rest = |agent| {
                    rest.iter()
                        .any(|row| row.0 == agent && !chosen.contains(row))
                };
                let gone = AGENTS.into_iter();
                gone.filter(|agent| chosen.iter().any(|(of, _)| of == agent) && !has_rest(*agent))
                    .collect()
            }
        };
        Work {
            steps,
            hook,
            forget,
            chosen,
            places,
        }
    }

    pub fn file(&self, (agent, path): &Key) -> Option<&FileFound> {
        let mut agents = self.found.agents.iter();
        let found = agents.find(|found| found.agent == *agent && found.file.path == *path);
        found.map(|found| &found.file)
    }

    /// A person has named this folder, so the others of the same agent are not meant.
    pub fn choose_only(&mut self, agent: Agent, folder: &str) {
        let rows = rows(&self.found, self.goal);
        let of_agent = || rows.iter().filter(|row| row.agent == agent);
        let is_named = |row: &&Row| row.folders.iter().any(|found| is_same(folder, found));
        if of_agent().any(|row| is_named(&row)) {
            for row in of_agent() {
                match is_named(&row) {
                    true => self.left_out.remove(&key(row)),
                    false => self.left_out.insert(key(row)),
                };
            }
        }
    }
}

fn rows_with_entries(found: &Found) -> Vec<Key> {
    let rows = rows(found, Goal::Remove);
    let with = rows.iter().filter(|row| row.has_step());
    with.map(key).collect()
}

/// The server has put its home folder in the place of `~`.
fn is_same(typed: &str, found: &str) -> bool {
    let typed = typed.trim_end_matches('/');
    match typed.strip_prefix('~') {
        Some(rest) => found.ends_with(rest),
        None => typed == found,
    }
}

/// Of the file itself, whatever the version of the agent is. None: it is not among them.
pub fn setup_now(found: &Found, wanted: &Key) -> Option<Setup> {
    let rows = rows(found, Goal::Remove);
    let row = rows.iter().find(|row| key(row) == *wanted)?;
    match &row.state {
        State::Known { setup, .. } => Some(*setup),
        State::Refused(_) | State::Shared(_) => None,
    }
}

pub fn has_script(found: &Found) -> bool {
    matches!(found.script, ScriptFound::Current | ScriptFound::Old)
}

pub fn is_new(file: &FileFound) -> bool {
    matches!(file.content, Content::Missing)
}
