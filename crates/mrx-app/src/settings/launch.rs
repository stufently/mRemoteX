//! The commands that start the agents in a new session.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Entity, Window, div, px};
use mrx_core::{Agent, is_control_or_break};

use super::view::note;
use crate::strings;
use crate::workspace::Workspace;

/// A field with one command. It counts after Enter, or when the field is left.
pub(super) struct Launch {
    id: &'static str,
    agent: Agent,
    pub(super) field: Entity<InputState>,
    is_too_long: bool,
}

impl Launch {
    pub(super) fn all(
        workspace: &Entity<Workspace>,
        window: &mut Window,
        cx: &mut App,
    ) -> [Self; 5] {
        [
            ("launch-claude", Agent::Claude),
            ("launch-codex", Agent::Codex),
            ("launch-antigravity", Agent::Antigravity),
            ("launch-qwen", Agent::Qwen),
            ("launch-opencode", Agent::OpenCode),
        ]
        .map(|(id, agent)| {
            let command = command(workspace, agent, cx);
            Self {
                id,
                agent,
                field: cx.new(|cx| InputState::new(window, cx).default_value(command)),
                is_too_long: false,
            }
        })
    }

    /// Without control characters, which would be keys for the shell. An empty field means the
    /// default command. One that is too long stays in the field and does not count.
    pub(super) fn take(
        &mut self,
        workspace: &Entity<Workspace>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let typed = self.field.read(cx).text().to_string();
        let wanted: String = typed.chars().filter(|c| !is_control_or_break(*c)).collect();
        let wanted = match wanted.trim().is_empty() {
            true => self.agent.default_command(),
            // A space at the end can belong to the command.
            false => wanted.as_str(),
        };
        if command(workspace, self.agent, cx) != wanted {
            workspace.update(cx, |workspace, cx| {
                workspace.set_launch(self.agent, Some(wanted.to_owned()), cx);
            });
        }
        self.is_too_long = command(workspace, self.agent, cx) != wanted;
        if !self.is_too_long && typed != wanted {
            self.field.update(cx, |field, cx| {
                field.set_value(wanted.to_owned(), window, cx)
            });
        }
    }

    fn show(&self, cx: &App) -> Div {
        let (label, danger) = (strings::run(Some(self.agent)), cx.theme().danger);
        let error = self.is_too_long.then(|| {
            Label::new(strings::LAUNCH_TOO_LONG)
                .id((self.id, 2_usize))
                .text_xs()
                .text_color(danger)
        });
        v_flex()
            .gap_1()
            .child(
                h_flex()
                    .gap_2()
                    .child(div().w(px(80.)).flex_shrink_0().child(label))
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.field)
                                .id(self.id)
                                .small()
                                .aria_label(strings::launch_label(self.agent)),
                        ),
                    ),
            )
            .children(error)
    }
}

fn command(workspace: &Entity<Workspace>, agent: Agent, cx: &App) -> String {
    let session = &workspace.read(cx).document.session;
    session.launch_command(agent).to_owned()
}

pub(super) fn show(commands: &[Launch], cx: &App) -> Div {
    v_flex()
        .gap_2()
        .child(strings::LAUNCH)
        .children(commands.iter().map(|command| command.show(cx)))
        .child(note("launch-note", strings::LAUNCH_NOTE, cx))
}
