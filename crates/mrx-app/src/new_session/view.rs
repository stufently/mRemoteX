//! How the window for a new session looks.

use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::{ActiveTheme as _, IconName, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Entity, Window, div};
use mrx_core::Agent;

use super::NewSession;
use crate::check_box::with_enter;
use crate::strings;
use crate::visible::short_text;

/// The id of each choice, and what it starts.
const RUNS: [(&str, Option<Agent>); 6] = [
    ("run-shell", None),
    ("run-claude", Some(Agent::Claude)),
    ("run-codex", Some(Agent::Codex)),
    ("run-antigravity", Some(Agent::Antigravity)),
    ("run-qwen", Some(Agent::Qwen)),
    ("run-opencode", Some(Agent::OpenCode)),
];

impl NewSession {
    /// The last folders of this server. None: there are none.
    fn last_folders(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        if self.folders.is_empty() {
            return None;
        }
        let (folders, form) = (self.folders.clone(), cx.weak_entity());
        let button = Button::new("session-folders")
            .icon(IconName::ChevronDown)
            .tooltip(strings::LAST_FOLDERS)
            .accessibility_label(strings::LAST_FOLDERS)
            .dropdown_menu(move |menu, _, _| {
                (0..folders.len()).fold(menu, |menu, index| {
                    let (folders, form) = (Rc::clone(&folders), form.clone());
                    let item = PopupMenuItem::new(short_text(&folders[index]));
                    menu.item(item.on_click(move |_, window, cx| {
                        let _ = form.update(cx, |form, cx| {
                            form.choose_folder(&folders[index], window, cx);
                        });
                    }))
                })
            });
        Some(button)
    }

    fn runs(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let chosen = RUNS.iter().position(|(_, run)| *run == self.run);
        let group = RadioGroup::horizontal("session-run")
            .selected_index(chosen)
            .on_click(cx.listener(|form, index: &usize, _, cx| {
                form.run = RUNS.get(*index).and_then(|(_, run)| *run);
                cx.notify();
            }))
            .children(RUNS.map(|(id, run)| Radio::new(id).label(strings::run(run))));
        Self::with_enter(group, cx)
    }

    /// One press creates one session.
    fn with_enter(field: impl IntoElement, cx: &Context<Self>) -> Div {
        with_enter(
            div().child(field),
            cx.listener(|form, _, window, cx| form.create(window, cx)),
        )
    }
}

impl Render for NewSession {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (muted, danger) = (cx.theme().muted_foreground, cx.theme().danger);
        let part = |id: &'static str, label: &'static str| -> Div {
            v_flex().gap_1().child(
                Label::new(label)
                    .id((id, 1_usize))
                    .text_xs()
                    .text_color(muted),
            )
        };
        let input = |id: &'static str, label: &'static str, state: &Entity<InputState>| {
            Self::with_enter(Input::new(state).id(id).aria_label(label), cx)
        };
        let form = v_flex()
            .gap_3()
            .text_sm()
            .children(self.ends_unattached.then(|| {
                Label::new(strings::NEW_SESSION_CAN_END)
                    .id("session-warning")
                    .text_color(cx.theme().warning)
            }))
            .child(part("session-name", strings::SESSION_NAME).child(input(
                "session-name",
                strings::SESSION_NAME,
                &self.name,
            )))
            .child(
                part("session-folder", strings::SESSION_FOLDER).child(
                    h_flex()
                        .gap_1()
                        .child(
                            input("session-folder", strings::SESSION_FOLDER, &self.folder)
                                .flex_1()
                                .min_w_0(),
                        )
                        .children(self.last_folders(cx)),
                ),
            )
            .child(part("session-run", strings::RUN).child(self.runs(cx)))
            .children(
                self.problem
                    .clone()
                    .map(|problem| Label::new(problem).id("session-problem").text_color(danger)),
            )
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("session-cancel")
                            .label(strings::CANCEL)
                            .on_click(cx.listener(|form, _, window, cx| {
                                form.close(None, window, cx);
                            })),
                    )
                    .child(
                        self.typing.yes(
                            Button::new("session-create")
                                .primary()
                                .label(strings::CREATE)
                                .on_click(
                                    cx.listener(|form, _, window, cx| form.create(window, cx)),
                                ),
                        ),
                    ),
            );
        self.typing.around(form)
    }
}
