//! One file with settings, as the window shows it. Everything here is safe to show.

use mrx_agent_setup::edit::{Refused, Setup};
use mrx_agent_setup::{Goal, Row, State};
use mrx_core::Agent;

use super::shown::{Key, Shown, key};
use crate::strings;
use crate::visible::visible_text;

pub struct RowText {
    pub key: Key,
    /// The agent and its state.
    pub title: String,
    /// The program, the folders and the file.
    pub places: Vec<String>,
    pub notes: Vec<Note>,
    pub can_choose: bool,
    pub is_chosen: bool,
    /// It has a tick, although there is nothing to choose: an empty box looks like one that is not
    /// set up.
    pub is_done: bool,
}

pub struct Note {
    pub text: String,
    /// Something stands in the way of the status.
    pub is_warning: bool,
}

impl RowText {
    pub fn of(shown: &Shown, row: &Row) -> Self {
        let agent = row.agent;
        let title = match &row.state {
            State::Known { setup, .. } => strings::setup_state(agent, *setup),
            State::Refused(_) | State::Shared(_) => strings::setup_refused(agent),
        };
        Self {
            key: key(row),
            title,
            places: places(row),
            notes: notes(shown.goal, row),
            can_choose: shown.can_choose(row),
            is_chosen: shown.is_chosen(row),
            is_done: shown.goal == Goal::SetUp && !shown.can_choose(row) && is_set_up(row),
        }
    }
}

fn is_set_up(row: &Row) -> bool {
    let setup = match &row.state {
        State::Known { setup, .. } => *setup,
        State::Refused(_) | State::Shared(_) => return false,
    };
    setup == Setup::SetUp
}

fn places(row: &Row) -> Vec<String> {
    let mut places = Vec::new();
    if let Some(program) = &row.program {
        let path = visible_text(&program.path);
        places.push(match program.version {
            Some(version) => strings::program(&path, &strings::version(version)),
            None => path,
        });
    }
    let folders: Vec<_> = row.folders.iter().map(|path| visible_text(path)).collect();
    places.push(strings::setup_folders(&folders));
    places.push(strings::setup_file(&visible_text(&row.path)));
    places
}

fn notes(goal: Goal, row: &Row) -> Vec<Note> {
    let agent = row.agent;
    let mut notes = Vec::new();
    let mut add = |text: String, is_warning| notes.push(Note { text, is_warning });
    match &row.state {
        State::Known { .. } => {}
        State::Refused(refused) => {
            let has_program = *refused != Refused::NoVersion || row.program.is_some();
            add(strings::why_refused(agent, *refused, has_program), true);
        }
        State::Shared(other) => {
            let folder = row.folders.first().map_or("", String::as_str);
            let file = row.path.rsplit('/').next().unwrap_or_default();
            let (folder, other) = (visible_text(folder), visible_text(other));
            add(
                strings::shared_folder(&folder, &other, &visible_text(file)),
                true,
            );
        }
    }
    for warning in &row.warnings {
        add(strings::setup_warning(agent, *warning).to_owned(), true);
    }
    if goal == Goal::SetUp && agent == Agent::Codex {
        add(strings::CODEX_IN_BACKGROUND.to_owned(), false);
    }
    notes
}
