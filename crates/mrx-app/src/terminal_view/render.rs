//! How the terminal is put into the window.

use gpui_kit::prelude::*;
use gpui_kit::{Context, ElementInputHandler, MouseButton, MouseDownEvent, Window, canvas, div};

use super::paint::{self, Cursor, Overlay};
use super::{KEY_CONTEXT, TerminalView};

impl TerminalView {
    pub(super) fn overlay(&self, window: &Window) -> Overlay {
        let focused = window.is_window_active() && self.focus.is_focused(window);
        Overlay {
            cursor: if focused {
                Cursor::Block
            } else {
                Cursor::Outline
            },
            preedit: (!self.preedit.is_empty())
                .then(|| (self.preedit.clone().into(), self.input_cell())),
        }
    }
}

impl Render for TerminalView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let painted = view.clone();
        div()
            .id("terminal")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .on_key_down(cx.listener(Self::on_key_down))
            .on_scroll(cx.listener(Self::on_wheel))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, _: &MouseDownEvent, window, cx| view.focus.focus(window, cx)),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|view, _: &MouseDownEvent, window, cx| {
                    view.focus.focus(window, cx);
                    view.paste_clipboard(window, cx);
                }),
            )
            .child(
                canvas(
                    move |bounds, window, cx| {
                        view.update(cx, |view, cx| view.layout(bounds, window, cx))
                    },
                    move |bounds, metrics, window, cx| {
                        let view = painted.read(cx);
                        let (screen, focus) = (view.screen.clone(), view.focus.clone());
                        let overlay = view.overlay(window);
                        paint::screen(bounds, &metrics, &screen, overlay, window, cx);
                        let input = ElementInputHandler::new(bounds, painted);
                        window.handle_input(&focus, input, cx);
                    },
                )
                .size_full(),
            )
    }
}
