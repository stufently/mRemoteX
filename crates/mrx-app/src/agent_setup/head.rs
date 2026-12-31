//! What stands before the agents: how the last change has ended, what to do, and how many there are.

use std::collections::BTreeSet;

use gpui_kit::component::label::Label;
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, div};
use mrx_agent_setup::Goal;

use super::AgentSetup;
use crate::check_box::with_enter;
use crate::strings;

impl AgentSetup {
    /// In one line: in a low window the first agent has to be in view under it.
    pub(super) fn head(&self, cx: &Context<Self>) -> Div {
        // One with two folders has two rows.
        let agents: BTreeSet<_> = self.rows.iter().map(|row| row.key.0).collect();
        let count = (!agents.is_empty()).then(|| {
            Label::new(strings::agents_found(agents.len()))
                .id("setup-count")
                .text_color(cx.theme().muted_foreground)
        });
        h_flex()
            .flex_wrap()
            .justify_between()
            .gap_x_3()
            .child(self.goals(cx))
            .children(count)
    }

    fn goals(&self, cx: &Context<Self>) -> Div {
        const GOALS: [Goal; 2] = [Goal::SetUp, Goal::Remove];
        let group = RadioGroup::horizontal("setup-goal")
            .selected_index(GOALS.iter().position(|goal| *goal == self.goal))
            .disabled(self.busy.is_some())
            .on_click(cx.listener(|this, index: &usize, _, cx| {
                if let Some(goal) = GOALS.get(*index) {
                    this.choose_goal(*goal, cx);
                }
            }))
            .child(Radio::new("goal-set-up").label(strings::GOAL_SET_UP))
            .child(Radio::new("goal-remove").label(strings::GOAL_REMOVE));
        h_flex()
            .gap_3()
            .child(
                Label::new(strings::SETUP_GOAL)
                    .id("setup-goal-label")
                    .text_xs()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(with_enter(div().child(group), |_, _, _| {}))
    }

    pub(super) fn outcomes(&self, cx: &Context<Self>) -> Option<Div> {
        let (good, bad) = (cx.theme().success, cx.theme().danger);
        let outcomes = self.outcomes.iter().enumerate().map(|(index, outcome)| {
            Label::new(outcome.text.clone())
                .id(("setup-outcome", index))
                .text_color(if outcome.is_good { good } else { bad })
        });
        (!self.outcomes.is_empty()).then(|| v_flex().gap_1().children(outcomes))
    }
}
