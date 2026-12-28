//! A terminal and how its session is doing.

use gpui_kit::component::button::Button;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, Hsla, SharedString, div, px};

use super::super::MainWindow;
use crate::session_tab::{SessionTab, TabState};
use crate::strings;
use crate::tmux::TmuxTab;

/// The terminal under a line that says how the session is doing.
pub(super) fn session(tab: &SessionTab, cx: &Context<MainWindow>) -> AnyElement {
    let is_local = tab.is_local();
    let tmux = tab.tmux.as_ref();
    let state: SharedString = match &tab.state {
        TabState::Waiting if is_local => strings::SHELL_NOT_STARTED_YET.into(),
        TabState::Connecting if is_local => strings::LOOKING_FOR_SHELL.into(),
        TabState::Connected if is_local => strings::SHELL_RUNS.into(),
        TabState::Waiting => strings::NOT_CONNECTED_YET.into(),
        TabState::Connecting => tmux.map_or(strings::CONNECTING, TmuxTab::progress).into(),
        TabState::Connected => strings::CONNECTED.into(),
        TabState::Ended(reason) => reason.clone(),
    };
    let place = match &tab.origin.host {
        Some(host) => strings::address(host),
        None => tab.origin.name.clone(),
    };
    let color = state_color(tab, cx);
    let line = state_line(color)
        .child(
            div()
                .flex_shrink_0()
                .max_w(px(400.))
                .truncate()
                .child(place),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .when(tab.is_over(), |this| this.text_color(color))
                .child(state),
        )
        .children(
            tmux.filter(|tmux| tmux.incomplete && tab.is_connected())
                .map(|_| Label::new(strings::SESSION_INCOMPLETE).id("session-incomplete")),
        )
        .children(tmux.filter(|tmux| tmux.is_gone).map(|_| {
            // Nothing creates a session yet.
            Button::new("new-session")
                .xsmall()
                .label(strings::NEW_SESSION)
                .disabled(true)
        }))
        .children(tab.can_connect().then(|| {
            let id = tab.id;
            Button::new("connect-tab")
                .xsmall()
                .label(match (&tab.state, is_local) {
                    (TabState::Waiting, false) => strings::CONNECT,
                    (_, false) => strings::CONNECT_AGAIN,
                    (TabState::Waiting, true) => strings::START_SHELL,
                    (_, true) => strings::START_SHELL_AGAIN,
                })
                .on_click(cx.listener(move |main, _, window, cx| {
                    // Before the question of the login, so that the keyboard comes back here.
                    main.show_active(window, cx);
                    main.reconnect(id, window, cx);
                }))
        }));
    v_flex()
        .flex_1()
        .min_h_0()
        .child(line)
        .child(div().flex_1().min_h_0().child(tab.view.clone()))
        .into_any_element()
}

/// The line over a terminal, still without its texts.
pub(super) fn state_line(color: Hsla) -> Div {
    h_flex()
        .flex_shrink_0()
        .gap_2()
        .px_2()
        .py_1()
        .text_sm()
        .child(dot(color))
}

pub(super) fn state_color(tab: &SessionTab, cx: &Context<MainWindow>) -> Hsla {
    let theme = cx.theme();
    match tab.state {
        TabState::Waiting => theme.muted_foreground,
        TabState::Connecting => theme.warning,
        TabState::Connected => theme.success,
        TabState::Ended(_) => theme.danger,
    }
}

pub(super) fn dot(color: Hsla) -> impl IntoElement {
    div().flex_shrink_0().size_2().rounded_full().bg(color)
}
