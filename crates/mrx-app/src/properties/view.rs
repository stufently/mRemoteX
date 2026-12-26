//! How the properties look.

use gpui_kit::component::button::{Button, ButtonGroup};
use gpui_kit::component::input::{Escape, Input};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, SharedString, Window, div};
use mrx_core::{Node, NodeKind, Resolved, SecretKind};

use super::fields::{Field, sourced};
use super::{Properties, TextField};
use crate::strings;

impl Render for Properties {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tree = &self.workspace.read(cx).document.tree;
        let found = self
            .node
            .and_then(|id| Some((tree.get(id)?, tree.resolve(id)?)));
        let content = match found {
            Some((node, settings)) => self.fields(node, &settings, cx),
            None => v_flex().p_3().child(
                Label::new(strings::NOT_SELECTED)
                    .id("not-selected")
                    .text_sm()
                    .text_color(cx.theme().muted_foreground),
            ),
        };
        div()
            .id("properties")
            .size_full()
            .overflow_y_scroll()
            .child(content)
    }
}

impl Properties {
    fn fields(&self, node: &Node, settings: &Resolved, cx: &Context<Self>) -> Div {
        let is_server = matches!(node.kind, NodeKind::Server { .. });
        let text = |field| self.text_field(field, node, settings, cx);
        let muted = cx.theme().muted_foreground;
        v_flex()
            .p_3()
            .gap_3()
            .child(text(Field::Name))
            .children(is_server.then(|| text(Field::Host)))
            .child(text(Field::Port))
            .child(text(Field::User))
            .child(self.auth(node, settings, cx))
            .child(self.secret(SecretKind::Password, settings, cx))
            .child(text(Field::Key))
            // It belongs to the key of the same node.
            .children(
                node.own
                    .key_files
                    .is_some()
                    .then(|| self.secret(SecretKind::Passphrase, settings, cx)),
            )
            .child(
                text(Field::Command).child(
                    Label::new(strings::COMMAND_IS_PLAIN_TEXT)
                        .id("command-note")
                        .text_xs()
                        .text_color(muted),
                ),
            )
            .child(text(Field::Keepalive))
    }

    fn text_field(
        &self,
        field: Field,
        node: &Node,
        settings: &Resolved,
        cx: &Context<Self>,
    ) -> Div {
        let TextField { input, opened, .. } = self.text(field);
        let ids = field.ids();
        let is_own = *opened || field.own_text(node).is_some();
        let switch = (!ids.own.is_empty()).then(|| {
            ButtonGroup::new(ids.input)
                .xsmall()
                .outline()
                .child(
                    Button::new(ids.own)
                        .label(strings::OWN)
                        .selected(is_own)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if !is_own {
                                this.open(field, window, cx);
                            }
                        })),
                )
                .child(
                    Button::new(ids.inherit)
                        .label(strings::INHERIT)
                        .selected(!is_own)
                        .on_click(cx.listener(move |this, _, window, cx| match field {
                            Field::Key => this.inherit_key(window, cx),
                            _ => this.inherit(field, window, cx),
                        })),
                )
        });
        let problem = self.problem.as_ref().filter(|(other, _)| *other == field);
        let more_keys = node.own.key_files.as_ref().map_or(0, Vec::len);
        let more_keys =
            (field == Field::Key && more_keys > 1).then(|| strings::more_keys(more_keys - 1));
        let content = match is_own {
            true => h_flex()
                .gap_1()
                .on_action(cx.listener(move |this, _: &Escape, window, cx| {
                    this.reset(field, window, cx);
                }))
                .child(
                    Input::new(input)
                        .id(ids.input)
                        .small()
                        .aria_label(field.label()),
                ),
            false => {
                let (value, from) = field.value(settings);
                let tree = &self.workspace.read(cx).document.tree;
                h_flex()
                    .gap_1()
                    .child(self.value(ids.input, sourced(&value, from, tree), cx))
            }
        };
        let browse = (field == Field::Key).then(|| {
            Button::new("prop-key-browse")
                .small()
                .label(strings::BROWSE)
                .on_click(cx.listener(|this, _, window, cx| this.browse(window, cx)))
        });
        self.row(field.label(), switch, cx)
            .child(content.children(browse))
            .children(more_keys.map(|text| Label::new(text).id("more-keys").text_xs()))
            .children(problem.map(|(_, problem)| self.error(problem, cx)))
    }

    pub(super) fn row(
        &self,
        label: &'static str,
        switch: Option<ButtonGroup>,
        cx: &Context<Self>,
    ) -> Div {
        v_flex().gap_1().child(
            h_flex()
                .flex_wrap()
                .justify_between()
                .gap_1()
                .child(
                    Label::new(label)
                        .id(label)
                        .text_xs()
                        .text_color(cx.theme().muted_foreground),
                )
                .children(switch),
        )
    }

    pub(super) fn value(
        &self,
        id: &'static str,
        text: String,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .flex_1()
            .min_w_0()
            .text_sm()
            .text_color(cx.theme().foreground)
            .child(Label::new(text).id((id, 1_usize)))
    }

    fn error(&self, problem: &SharedString, cx: &Context<Self>) -> impl IntoElement + use<> {
        Label::new(problem.clone())
            .id("prop-problem")
            .text_xs()
            .text_color(cx.theme().danger)
    }
}
