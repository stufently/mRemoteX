//! The question of a server that wants to copy, between the state of the tab and its terminal. The
//! keyboard stays in the terminal.

use gpui_kit::component::button::Button;
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, ClickEvent, Context};

use super::super::MainWindow;
use super::super::tmux::server_of;
use crate::clipboard::from_server::Answer;
use crate::session_tab::SessionTab;
use crate::strings;
use crate::visible::visible_text;

/// None: the server has not asked, or has its answer.
pub(super) fn clipboard_bar(
    main: &MainWindow,
    tab: &SessionTab,
    cx: &Context<MainWindow>,
) -> Option<AnyElement> {
    let typing = tab.from_server.typing()?;
    let connection = (tab.id, tab.attempt);
    let button = |id, label, answer| {
        Button::new(id).xsmall().label(label).on_click(cx.listener(
            move |main, event: &ClickEvent, window, cx| {
                main.answer_copy(connection, answer, window, cx);
                if matches!(event, ClickEvent::Keyboard(_)) {
                    // The button that had it has gone.
                    main.focus_active(window, cx);
                }
            },
        ))
    };
    let buttons = h_flex()
        .gap_2()
        // Windows can bring the click that activates the window before it says so.
        .capture_any_mouse_down(|_, window, cx| {
            if !window.is_window_active() {
                cx.stop_propagation();
            }
        })
        .child(button(
            "clipboard-allow",
            strings::ALLOW_FOR_SERVER,
            Answer::Allow,
        ))
        .child(button(
            "clipboard-not-now",
            strings::NOT_NOW,
            Answer::NotNow,
        ))
        .child(button("clipboard-never", strings::NEVER, Answer::Never));
    let question = strings::wants_to_copy(&server_name(main, tab, cx));
    let bar = h_flex()
        // A press on the question of another connection is no answer to this one.
        .id(format!("clipboard-{}-{}", tab.id, tab.attempt))
        .flex_shrink_0()
        .gap_2()
        .px_2()
        .py_1()
        .text_sm()
        .border_y_1()
        .border_color(cx.theme().warning)
        .child(
            Label::new(question)
                .id("clipboard-question")
                .flex_1()
                .min_w_0(),
        )
        // "Never" and "Not now" are answers too, and nobody would notice them.
        .child(typing.yes(buttons).flex_shrink_0());
    Some(bar.into_any_element())
}

/// The name in the tree. A tab can have the one of its session.
fn server_name(main: &MainWindow, tab: &SessionTab, cx: &Context<MainWindow>) -> String {
    let workspace = main.stage.workspace().zip(server_of(tab));
    let name = workspace.and_then(|(workspace, server)| {
        let node = workspace.read(cx).document.tree.get(server)?;
        Some(visible_text(&node.name))
    });
    name.or_else(|| tab.origin.host.as_ref().map(strings::address))
        .unwrap_or_default()
}
