//! A terminal and how its session is doing.

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, Hsla, TestSupportExt as _, div, px};
use mrx_core::{NodeId, SavedTab};

use super::super::MainWindow;
use super::clipboard_bar::clipboard_bar;
use super::picture::picture_line;
use crate::session_tab::{SessionTab, TabState};
use crate::{readable, strings};

/// The terminal under a line that says how the session is doing. That line has always the same height:
/// its texts change with every try to connect, and the terminal must not.
pub(super) fn session(main: &MainWindow, tab: &SessionTab, cx: &Context<MainWindow>) -> AnyElement {
    let is_local = tab.is_local();
    let tmux = tab.tmux.as_ref();
    // It is drawn anew every second, which is enough for a countdown.
    let state = main.state_text(tab, cx.background_executor().now());
    // A countdown would stand still in the tooltip.
    let hint = match tab.why_it_comes_back() {
        Some(why) if !main.waits_for_answer(tab) => why.into(),
        _ => state.clone(),
    };
    let place = match &tab.origin.host {
        Some(host) => strings::address(host),
        None => tab.origin.name.clone(),
    };
    let color = main.state_color(tab, cx);
    let line = state_line(color)
        .bg(cx.theme().tab_active)
        .child(
            readable::line("session-place", place)
                .max_w(px(400.))
                .test_support(),
        )
        .child(
            readable::line_with_hint("session-state", state, hint)
                .flex_1()
                .when(tab.is_over() || main.waits_for_answer(tab), |this| {
                    this.text_color(color)
                })
                .test_support(),
        )
        .children(
            tmux.filter(|tmux| tmux.incomplete && tab.is_connected())
                .map(|_| {
                    readable::line("session-incomplete", strings::SESSION_INCOMPLETE).test_support()
                }),
        )
        .children(picture_line(tab, cx))
        .children(gone_from(tab).map(|server| {
            Button::new("new-session")
                .xsmall()
                .flex_shrink_0()
                .label(strings::NEW_SESSION)
                .on_click(cx.listener(move |main, _, window, cx| {
                    main.new_session(server, window, cx);
                }))
        }))
        .children(tab.can_connect().then(|| {
            let id = tab.id;
            Button::new("connect-tab")
                .xsmall()
                .flex_shrink_0()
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
        .children(clipboard_bar(main, tab, cx))
        .child(
            // The field lies over the terminal, which must not change its size: the program on the
            // server would draw everything anew.
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(tab.view.clone())
                .children(tab.search.clone()),
        )
        .into_any_element()
}

/// The server, if the session of the tab is not there any more.
fn gone_from(tab: &SessionTab) -> Option<NodeId> {
    match tab.origin.saved {
        SavedTab::Tmux { server, .. } if tab.tmux.as_ref()?.is_gone => Some(server),
        _ => None,
    }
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

impl MainWindow {
    pub(in crate::main_window) fn state_color(&self, tab: &SessionTab, cx: &Context<Self>) -> Hsla {
        let theme = cx.theme();
        match tab.state {
            _ if self.waits_for_answer(tab) => theme.info,
            _ if tab.comes_back() => theme.warning,
            TabState::Waiting => theme.muted_foreground,
            TabState::Connecting => theme.warning,
            TabState::Connected => theme.success,
            TabState::Ended(_) => theme.danger,
        }
    }
}

pub(super) fn dot(color: Hsla) -> impl IntoElement {
    div().flex_shrink_0().size_2().rounded_full().bg(color)
}
