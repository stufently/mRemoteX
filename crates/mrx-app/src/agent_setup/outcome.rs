//! What has become of a change. Only the files say it: an answer can get lost.

use mrx_agent_setup::Goal;
use mrx_agent_setup::edit::Setup;
use mrx_agent_setup::find::Found;
use mrx_agent_setup::write::{HookScript, Written, check};
use mrx_core::Agent;

use super::shown::{Key, Work, has_script, setup_now};
use crate::strings;
use crate::visible::visible_text;

/// A change that has gone out.
pub struct Sent {
    pub goal: Goal,
    pub work: Work,
    /// What the server has said about each step.
    pub said: Vec<Written>,
}

#[derive(PartialEq, Eq)]
pub struct Outcome {
    pub text: String,
    pub is_good: bool,
}

impl Sent {
    /// `found`: from a search after the change.
    pub fn outcomes(&self, found: &Found) -> Vec<Outcome> {
        let checked: Vec<_> = check(&self.work.steps, found)
            .into_iter()
            .map(|(_, written)| written)
            .collect();
        let mut outcomes = Vec::new();
        let mut add = |text, is_good| {
            let outcome = Outcome { text, is_good };
            if !outcomes.contains(&outcome) {
                outcomes.push(outcome);
            }
        };
        for key in &self.work.chosen {
            let index = self.step_of(key);
            let checked = index.and_then(|index| checked.get(index).copied());
            let said = index.and_then(|index| self.said.get(index).copied());
            let (text, is_good) = self.of_file(key, checked, said, setup_now(found, key));
            add(text, is_good);
        }
        if self.work.hook == HookScript::Remove {
            match has_script(found) {
                true => add(strings::script_stays(), false),
                false => add(strings::script_gone(), true),
            }
        }
        outcomes
    }

    /// The steps are in the order of the files that have one.
    fn step_of(&self, key: &Key) -> Option<usize> {
        self.work.places.iter().position(|place| place == key)
    }

    fn of_file(
        &self,
        (agent, path): &Key,
        checked: Option<Written>,
        said: Option<Written>,
        now: Option<Setup>,
    ) -> (String, bool) {
        let agent: Agent = *agent;
        match (self.goal, now, checked) {
            (Goal::SetUp, Some(Setup::SetUp), _) => return (strings::is_set_up(agent), true),
            (Goal::Remove, _, Some(Written::Done)) => return (strings::is_removed(agent), true),
            // The entries are right, or there was nothing to do with them.
            (Goal::SetUp, Some(Setup::NeedsUpdate), None | Some(Written::Done)) => {
                return (strings::script_missing(agent), false);
            }
            _ => {}
        }
        let written = match (checked, said) {
            (Some(Written::Failed), Some(Written::Busy)) => Written::Busy,
            (checked, _) => checked.unwrap_or(Written::Unknown),
        };
        let is_open = said == Some(Written::Unknown);
        let path = visible_text(path);
        let mut text = strings::not_written(agent, &path, written, is_open);
        if self.goal == Goal::Remove && written == Written::Changed {
            let name = path.rsplit('/').next().unwrap_or_default();
            text = format!("{text} {}", strings::copy_can_be_left(name));
        }
        (text, false)
    }
}
