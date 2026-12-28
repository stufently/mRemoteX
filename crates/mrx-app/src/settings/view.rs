//! The dialog of the settings. Everything counts at once, so there is no "Save".

use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::InputEvent;
use gpui_kit::component::label::Label;
use gpui_kit::component::radio::RadioGroup;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, Entity, Subscription, Window, px};
use mrx_store::ThemeChoice;

use super::launch::{self, Launch};
use super::number::Number;
use super::{Kind, change, current, master};
use crate::check_box::with_enter;
use crate::strings;
use crate::workspace::Workspace;

const THEMES: [ThemeChoice; 3] = [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark];

pub struct SettingsView {
    workspace: Entity<Workspace>,
    numbers: [Number; 2],
    commands: [Launch; 4],
    dialog: Option<DialogId>,
    _events: Vec<Subscription>,
}

pub fn open(workspace: Entity<Workspace>, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| SettingsView::new(workspace, window, cx));
    let shown = view.clone();
    let dialog = window.open_dialog(cx, move |dialog, _, _| {
        let closed = shown.clone();
        dialog
            .title(strings::SETTINGS)
            .w(px(520.))
            // A click next to the window must not lose a number that is not possible yet.
            .overlay_closable(false)
            // Enter in a field takes the number and leaves the dialog open.
            .on_ok(|_, _, _| false)
            .on_close(move |_, window, cx| {
                closed.update(cx, |this, cx| this.take_fields(window, cx));
            })
            .child(shown.clone())
    });
    view.update(cx, |this, _| this.dialog = Some(dialog));
}

impl SettingsView {
    fn new(workspace: Entity<Workspace>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = current(cx);
        let numbers = Number::all(&settings, window, cx);
        let commands = Launch::all(&workspace, window, cx);
        let numbered = numbers.iter().map(|number| &number.field);
        let fields = numbered.chain(commands.iter().map(|command| &command.field));
        let mut events: Vec<_> = fields
            .map(|field| {
                cx.subscribe_in(field, window, |this: &mut Self, _, event, window, cx| {
                    if let InputEvent::PressEnter { .. } | InputEvent::Blur = event {
                        this.take_fields(window, cx);
                    }
                })
            })
            .collect();
        events.push(cx.observe(&workspace, |_, _, cx| cx.notify()));
        Self {
            workspace,
            numbers,
            commands,
            dialog: None,
            _events: events,
        }
    }

    fn take_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for number in &mut self.numbers {
            number.take(cx);
        }
        for command in &mut self.commands {
            command.take(&self.workspace, window, cx);
        }
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.take_fields(window, cx);
        if let Some(dialog) = self.dialog.take() {
            window.close_dialog_by_id(dialog, cx);
        }
    }

    /// In the place of this dialog: what goes wrong there can have its buttons in the window.
    fn open_master(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
        master::open(kind, self.workspace.clone(), window, cx);
    }

    fn master(&self, cx: &Context<Self>) -> Div {
        let workspace = self.workspace.read(cx);
        let busy = workspace.is_changing_master();
        let is_on = workspace.has_master_password();
        let commands = match is_on {
            true => vec![
                ("master-change", strings::CHANGE_MASTER, Kind::Change),
                ("master-remove", strings::REMOVE_MASTER, Kind::TurnOff),
            ],
            false => vec![("master-set", strings::SET_MASTER, Kind::TurnOn)],
        };
        let state = match is_on {
            true => strings::MASTER_IS_ON,
            false => strings::MASTER_IS_OFF,
        };
        v_flex()
            .gap_2()
            .child(strings::MASTER_PASSWORD)
            .child(note("master-state", state, cx))
            .child(
                h_flex()
                    .gap_2()
                    .children(commands.into_iter().map(|(id, label, kind)| {
                        Button::new(id)
                            .label(label)
                            .disabled(busy)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_master(kind, window, cx);
                            }))
                    })),
            )
    }
}

pub(super) fn note(id: &'static str, text: &'static str, cx: &App) -> impl IntoElement + use<> {
    Label::new(text)
        .id((id, 1_usize))
        .text_xs()
        .text_color(cx.theme().muted_foreground)
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = current(cx);
        let danger = cx.theme().danger;
        let problem = super::problem(cx).map(|problem| {
            Label::new(problem)
                .id("settings-problem")
                .text_color(danger)
        });
        let chosen = THEMES.iter().position(|theme| *theme == settings.theme);
        let themes = RadioGroup::horizontal("theme")
            .selected_index(chosen)
            .on_click(|index, _, cx| {
                if let Some(theme) = THEMES.get(*index) {
                    change(cx, |settings| settings.theme = *theme);
                }
            })
            .children(THEMES.map(strings::theme));
        v_flex()
            .w_full()
            .gap_4()
            .text_sm()
            .children(problem)
            .child(
                v_flex()
                    .gap_2()
                    .child(strings::THEME)
                    .child(themes)
                    .child(note("theme-note", strings::TERMINAL_IS_DARK, cx)),
            )
            .child(with_enter(
                Checkbox::new("right-click-pastes")
                    .label(strings::RIGHT_CLICK_PASTES)
                    .checked(settings.right_click_pastes)
                    .on_click(|checked, _, cx| {
                        change(cx, |settings| settings.right_click_pastes = *checked);
                    }),
                // Every change counts at once, so there is nothing to send.
                |_, _, _| {},
            ))
            .children(self.numbers.iter().map(|number| number.show(cx)))
            .child(launch::show(&self.commands, cx))
            .child(self.master(cx))
            .child(
                h_flex().justify_end().child(
                    Button::new("settings-close")
                        .label(strings::CLOSE)
                        .on_click(cx.listener(|this, _, window, cx| this.close(window, cx))),
                ),
            )
    }
}
