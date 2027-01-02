//! How the properties look.

use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::input::{Escape, Input};
use gpui_kit::component::label::Label;
use gpui_kit::component::{
    ActiveTheme as _, IconName, Selectable as _, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, Window, div};
use mrx_core::{Node, NodeKind, Resolved, SecretKind};

use super::fields::{Field, sourced};
use super::{Properties, PropertiesRequest, TextField};
use crate::strings;

impl Render for Properties {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tree = &self.workspace.read(cx).document.tree;
        let found = self
            .node
            .and_then(|id| Some((tree.get(id)?, tree.resolve(id)?)));
        let content = match found {
            Some((node, settings)) => self.fields(node, &settings, cx),
            None => h_flex()
                .p_3()
                .gap_1()
                .items_start()
                .child(
                    div().flex_1().min_w_0().child(
                        Label::new(strings::NOT_SELECTED)
                            .id("not-selected")
                            .text_sm()
                            .text_color(cx.theme().muted_foreground),
                    ),
                )
                .child(self.hide_button(cx)),
        };
        div()
            .id("properties")
            .size_full()
            .overflow_y_scroll()
            .child(content)
    }
}

impl Properties {
    /// In the first row, whose right side is free. It scrolls with it, so it covers nothing.
    fn hide_button(&self, cx: &Context<Self>) -> Button {
        Button::new("hide-properties")
            .ghost()
            .xsmall()
            .icon(IconName::PanelBottom)
            .tooltip(strings::HIDE_PROPERTIES)
            .accessibility_label(strings::HIDE_PROPERTIES)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(PropertiesRequest::Hide)))
    }

    fn fields(&self, node: &Node, settings: &Resolved, cx: &Context<Self>) -> Div {
        if let NodeKind::Foreign { protocol, host } = &node.kind {
            return self.foreign_fields(node, protocol, host, settings, cx);
        }
        let is_server = matches!(node.kind, NodeKind::Server { .. });
        let text = |field| self.text_field(field, node, settings, cx);
        let muted = cx.theme().muted_foreground;
        let has_key = node
            .own
            .key_files
            .as_ref()
            .is_some_and(|keys| !keys.is_empty());
        v_flex()
            .p_3()
            .gap_3()
            .child(text(Field::Name))
            .children(is_server.then(|| text(Field::Host)))
            .child(text(Field::Description))
            .child(text(Field::Port))
            .child(text(Field::User))
            .child(self.auth(node, settings, cx))
            .child(self.secret(SecretKind::Password, settings, cx))
            .child(text(Field::Key).children(self.other_keys(node, settings, cx)))
            // It belongs to the first key of the same node.
            .children(has_key.then(|| self.secret(SecretKind::Passphrase, settings, cx)))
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

    pub(super) fn text_field(
        &self,
        field: Field,
        node: &Node,
        settings: &Resolved,
        cx: &Context<Self>,
    ) -> Div {
        let TextField {
            input,
            opened,
            problem,
            ..
        } = self.text(field);
        let ids = field.ids();
        let is_own = *opened || field.own_text(node).is_some();
        let in_folder = node.parent.is_some();
        let switch = (!ids.own.is_empty()).then(|| {
            ButtonGroup::new(ids.input)
                .xsmall()
                .outline()
                .child(
                    Button::new(ids.own)
                        .label(strings::own(in_folder))
                        .selected(is_own)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if !is_own {
                                this.open(field, window, cx);
                            }
                        })),
                )
                .child(
                    Button::new(ids.inherit)
                        .label(strings::inherit(in_folder))
                        .selected(!is_own)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.inherit(field, window, cx);
                        })),
                )
                .into_any_element()
        });
        let on_the_right = match field {
            Field::Name => Some(self.hide_button(cx).into_any_element()),
            _ => switch,
        };
        let content = match is_own {
            true => h_flex()
                .gap_1()
                .on_action(cx.listener(move |this, _: &Escape, window, cx| {
                    this.reset(field, window, cx);
                }))
                .child(
                    self.with_path(field, &input.read(cx).text().to_string())
                        .child(
                            Input::new(input)
                                .id(ids.input)
                                .small()
                                .aria_label(field.label()),
                        ),
                ),
            false => {
                let (value, from) = field.value(node, settings);
                let tree = &self.workspace.read(cx).document.tree;
                let shown = self.value(ids.input, sourced(&value, from, tree), cx);
                h_flex()
                    .gap_1()
                    .child(self.with_path(field, &value).child(shown))
            }
        };
        let browse = (field == Field::Key).then(|| {
            Button::new("prop-key-browse")
                .small()
                .label(strings::BROWSE)
                .on_click(cx.listener(|this, _, window, cx| this.browse(window, cx)))
        });
        self.row(field.label(), on_the_right, cx)
            .child(content.children(browse))
            .children(problem.as_ref().map(|problem| {
                Label::new(problem.clone())
                    .id(("prop-problem", field as usize))
                    .text_xs()
                    .text_color(cx.theme().danger)
            }))
    }

    pub(super) fn row(
        &self,
        label: &'static str,
        on_the_right: Option<AnyElement>,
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
                .children(on_the_right),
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
}
