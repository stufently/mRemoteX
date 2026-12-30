//! The field for settings in a folder that no agent on the server has told about.

use gpui_kit::component::button::Button;
use gpui_kit::component::input::Input;
use gpui_kit::component::label::Label;
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, div};
use mrx_core::Agent;

use super::AgentSetup;
use crate::check_box::with_enter;
use crate::strings;

/// The id of each choice.
const AGENTS: [(&str, Agent); 5] = [
    ("folder-claude", Agent::Claude),
    ("folder-codex", Agent::Codex),
    ("folder-antigravity", Agent::Antigravity),
    ("folder-qwen", Agent::Qwen),
    ("folder-opencode", Agent::OpenCode),
];

impl AgentSetup {
    /// Enter looks there, which changes nothing on the server.
    pub(super) fn folder_form(&self, cx: &Context<Self>) -> Div {
        let is_busy = self.busy.is_some();
        let chosen = AGENTS
            .iter()
            .position(|(_, agent)| *agent == self.folder_agent);
        let group = RadioGroup::horizontal("folder-agent")
            .selected_index(chosen)
            .disabled(is_busy)
            .on_click(cx.listener(|this, index: &usize, _, cx| {
                if let Some((_, agent)) = AGENTS.get(*index) {
                    this.folder_agent = *agent;
                    cx.notify();
                }
            }))
            .children(AGENTS.map(|(id, agent)| Radio::new(id).label(strings::agent_name(agent))));
        let look = |content: Div| {
            with_enter(
                content,
                cx.listener(|this, _, window, cx| this.look_in_folder(window, cx)),
            )
        };
        let input = Input::new(&self.folder)
            .id("setup-folder")
            .aria_label(strings::SETTINGS_FOLDER)
            .disabled(is_busy);
        v_flex()
            .gap_1()
            .child(
                Label::new(strings::OTHER_FOLDER)
                    .id("setup-folder-label")
                    .text_xs()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(look(div().child(group)))
            .child(
                h_flex()
                    .gap_1()
                    .child(look(div().child(input)).flex_1().min_w_0())
                    .child(
                        Button::new("setup-look-there")
                            .label(strings::LOOK_THERE)
                            .disabled(is_busy)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.look_in_folder(window, cx);
                            })),
                    ),
            )
            .children(self.folder_problem.map(|problem| {
                Label::new(problem)
                    .id("setup-folder-problem")
                    .text_xs()
                    .text_color(cx.theme().danger)
            }))
    }
}
