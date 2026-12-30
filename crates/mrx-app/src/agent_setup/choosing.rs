//! What the person chooses, and what the window shows of it.

use std::collections::BTreeSet;

use gpui_kit::Context;
use mrx_agent_setup::Goal;
use mrx_core::Agent;

use super::row::RowText;
use super::{AgentSetup, changes};

impl AgentSetup {
    pub(super) fn typed_agents(&self) -> BTreeSet<Agent> {
        self.typed.iter().map(|place| place.agent).collect()
    }

    /// Call it after each change of what is shown or chosen. The button waits until the person can
    /// have read it.
    pub(super) fn show_again(&mut self, cx: &mut Context<Self>) {
        let typed = self.typed_agents();
        let (mut rows, mut lines) = (Vec::new(), Vec::new());
        self.files = 0;
        if let Some(shown) = &self.shown {
            let found = shown.rows(&typed);
            let work = shown.work(&typed);
            self.files = work.files();
            lines = changes::changes(shown, &found, &work);
            rows = found.iter().map(|row| RowText::of(shown, row)).collect();
        }
        self.rows = rows;
        self.changes.set(lines);
        self.typing.again();
        cx.notify();
    }

    pub(super) fn choose_goal(&mut self, goal: Goal, cx: &mut Context<Self>) {
        if self.busy.is_some() || self.goal == goal {
            return;
        }
        self.goal = goal;
        self.left_out.clear();
        if let Some(shown) = &mut self.shown {
            shown.goal = goal;
            shown.left_out.clear();
        }
        self.outcomes.clear();
        self.show_again(cx);
    }

    pub(super) fn choose_row(&mut self, index: usize, is_chosen: bool, cx: &mut Context<Self>) {
        let (Some(row), Some(shown), None) = (self.rows.get(index), &mut self.shown, self.busy)
        else {
            return;
        };
        match is_chosen {
            true => shown.left_out.remove(&row.key),
            false => shown.left_out.insert(row.key.clone()),
        };
        self.show_again(cx);
    }
}
