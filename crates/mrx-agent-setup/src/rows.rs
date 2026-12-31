//! What the window shows and what can be done: one row for each file, not for each folder.

use std::fmt;

use mrx_core::Agent;
use zeroize::Zeroizing;

use crate::edit::{self, Change, Refused, Setup, Warning};
use crate::find::{Content, Found, FoundAgent, Program, ScriptFound};
use crate::write::Step;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goal {
    SetUp,
    Remove,
}

pub struct Row {
    pub agent: Agent,
    pub program: Option<Program>,
    /// The folders with this very file: a link in one can lead to the other.
    pub folders: Vec<String>,
    /// As the agent opens it.
    pub path: String,
    pub state: State,
    pub warnings: Vec<Warning>,
    step: Option<Step>,
}

pub enum State {
    /// With our lines for the consent of the person.
    Known {
        setup: Setup,
        added: Vec<String>,
    },
    Refused(Refused),
    /// The folder is made of links into this other one, but has no link to this file. Nothing is
    /// written there: the person can set up the other folder and make the link.
    Shared(String),
}

impl Row {
    /// What has to be written for the goal. None: nothing.
    pub fn into_step(self) -> Option<Step> {
        self.step
    }

    pub fn step(&self) -> Option<&Step> {
        self.step.as_ref()
    }

    pub fn has_step(&self) -> bool {
        self.step.is_some()
    }
}

/// Paths are nobody's business.
impl fmt::Debug for Row {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (agent, folders) = (self.agent, self.folders.len());
        let (state, warnings, step) = (&self.state, &self.warnings, &self.step);
        write!(
            f,
            "{agent:?} ({folders} folders, {state:?}, {warnings:?}, {step:?})"
        )
    }
}

impl fmt::Debug for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Known { setup, added } => write!(f, "{setup:?} and {} lines", added.len()),
            Self::Refused(refused) => write!(f, "{refused:?}"),
            Self::Shared(_) => f.write_str("Shared"),
        }
    }
}

pub fn rows(found: &Found, goal: Goal) -> Vec<Row> {
    let mut rows: Vec<(&str, Row)> = Vec::new();
    for agent in &found.agents {
        let real = agent.file.real.as_str();
        let same = rows.iter_mut().find(|(other, row)| {
            // A broken link leads nowhere.
            !real.is_empty() && *other == real && row.agent == agent.agent
        });
        match same {
            Some((_, row)) => {
                row.folders.push(agent.folder.clone());
                for warning in &agent.warnings {
                    if !row.warnings.contains(warning) {
                        row.warnings.push(*warning);
                    }
                }
            }
            None => {
                // A link in any of the folders would lose the file.
                let mut agents = found.agents.iter();
                let is_link = agents.any(|other| {
                    other.agent == agent.agent && other.file.real == real && other.file.is_link
                });
                rows.push((real, row(agent, is_link, found.script, goal)));
            }
        }
    }
    rows.into_iter().map(|(_, row)| row).collect()
}

/// `is_link`: a link leads to the file, here or in another folder.
fn row(found: &FoundAgent, is_link: bool, script: ScriptFound, goal: Goal) -> Row {
    let mut row = Row {
        agent: found.agent,
        program: found.program.clone(),
        folders: vec![found.folder.clone()],
        path: found.file.path.clone(),
        state: State::Refused(Refused::NotPlain),
        warnings: found.warnings.clone(),
        step: None,
    };
    let change = match change(found, is_link, script, goal) {
        Ok(change) => change,
        Err(state) => {
            row.state = state;
            return row;
        }
    };
    let Change {
        new,
        added,
        mut state,
        warnings,
    } = change;
    row.warnings.extend(warnings);
    let is_done = match goal {
        Goal::SetUp => state == Setup::SetUp,
        Goal::Remove => state == Setup::NotSetUp,
    };
    if !is_done {
        row.step = Some(Step::new(found, new));
    }
    // The entries alone do nothing.
    if state == Setup::SetUp && matches!(script, ScriptFound::Missing | ScriptFound::Old) {
        state = Setup::NeedsUpdate;
    }
    row.state = State::Known {
        setup: state,
        added,
    };
    row
}

fn change(
    found: &FoundAgent,
    is_link: bool,
    script: ScriptFound,
    goal: Goal,
) -> Result<Change, State> {
    let agent = found.agent;
    let file = &found.file;
    let refused = |refused| Err(State::Refused(refused));
    let old = match &file.content {
        Content::Text(text) => Some(text.as_slice()),
        Content::Missing => None,
        Content::Shared(other) => return Err(State::Shared(other.clone())),
        Content::TooLarge => return refused(Refused::TooLarge),
        Content::BrokenLink => return refused(Refused::BrokenLink),
        Content::NotPlain => return refused(Refused::NotPlain),
    };
    if goal == Goal::Remove {
        let mut change = edit::remove(agent, old).map_err(State::Refused)?;
        if is_link && change.new.is_none() && change.state != Setup::NotSetUp {
            // The link is not ours, and without its file it would lead to nothing.
            if agent == Agent::OpenCode {
                return refused(Refused::NotPlain);
            }
            change.new = Some(Zeroizing::new(b"{}\n".to_vec()));
        }
        return Ok(change);
    }
    let version = found.program.as_ref().and_then(|program| program.version);
    match version {
        _ if script == ScriptFound::Foreign => refused(Refused::ForeignScript),
        None => refused(Refused::NoVersion),
        Some(version) if version.is_too_old(agent) => refused(Refused::TooOld),
        Some(_) => edit::plan(agent, old).map_err(State::Refused),
    }
}
