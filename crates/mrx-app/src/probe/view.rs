//! How the probe looks.

use std::time::Duration;

use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Window, div, px};

use super::alerts::LATER;
use super::changes;
use super::window::Probe;
use crate::{readable, strings};

type Act = fn(&mut Probe, &mut Window, &mut Context<Probe>);

fn button(id: &'static str, label: &'static str, act: Act, cx: &Context<Probe>) -> Button {
    let click = cx.listener(move |probe, _, window, cx| act(probe, window, cx));
    Button::new(id).small().label(label).on_click(click)
}

fn group(title: &'static str, buttons: impl IntoIterator<Item = Button>) -> Div {
    h_flex()
        .gap_2()
        .child(div().w(px(110.)).flex_shrink_0().child(title))
        .children(buttons)
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let is_off = self.is_cleaned;
        let alerts = [
            button(
                "alert-now",
                strings::ALERT_NOW,
                |probe, window, cx| probe.alert(Duration::ZERO, window, cx),
                cx,
            )
            .disabled(is_off),
            button(
                "alert-later",
                strings::ALERT_LATER,
                |probe, window, cx| probe.alert(LATER, window, cx),
                cx,
            )
            .disabled(is_off),
            button(
                "alerts-away",
                strings::TAKE_ALERTS_AWAY,
                |probe, _, cx| probe.take_away(cx),
                cx,
            ),
        ];
        let number = |id, label, act: Act| button(id, label, act, cx);
        let taskbar = [
            number("number-3", strings::NUMBER_3, |probe, window, cx| {
                probe.set_number(Some(3), window, cx);
            }),
            number("number-12", strings::NUMBER_12, |probe, window, cx| {
                probe.set_number(Some(12), window, cx);
            }),
            number("no-number", strings::NO_NUMBER, |probe, window, cx| {
                probe.set_number(None, window, cx);
            }),
            number("flash", strings::FLASH, Probe::flash),
        ];
        let windows = [
            button(
                "setting",
                strings::SHOW_SETTING,
                |probe, _, cx| probe.show_setting(cx),
                cx,
            ),
            button(
                "changes",
                strings::SHOW_CHANGES,
                |_, window, cx| changes::open(window, cx),
                cx,
            ),
            button(
                "clean",
                strings::CLEAN_REGISTRY,
                |probe, _, cx| probe.clean(cx),
                cx,
            )
            .disabled(is_off),
            button("copy-result", strings::COPY_RESULT, Probe::copy, cx),
        ];
        let activator = Checkbox::new("activator")
            .label(strings::USE_ACTIVATOR)
            .checked(self.has_activator)
            .disabled(is_off)
            .on_click(cx.listener(|probe, on: &bool, _, cx| probe.set_activator(*on, cx)));
        v_flex()
            .size_full()
            .p_4()
            .gap_3()
            .text_sm()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(readable::text("probe-note", strings::PROBE_NOTE).text_color(muted))
            .child(group(strings::PROBE_ALERTS, alerts))
            .child(group(strings::PROBE_TASKBAR, taskbar))
            .child(group(strings::PROBE_WINDOWS, windows))
            .child(activator)
            .child(strings::PROBE_JOURNAL)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .p_2()
                    .border_1()
                    .border_color(cx.theme().border)
                    .overflow_y_scrollbar()
                    .child(readable::text("probe-journal", self.journal.newest_first())),
            )
    }
}
