//! How the terminal is put into the window.

use gpui_kit::prelude::*;
use gpui_kit::{
    Context, DispatchPhase, ElementInputHandler, Entity, Hitbox, HitboxBehavior, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Window, canvas, div,
};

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
            link: self.links.cells(),
        }
    }
}

impl Render for TerminalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.blur.is_none() {
            let focus = self.focus.clone();
            self.blur = Some(cx.on_blur(&focus, window, |view, _, cx| view.on_blur(cx)));
        }
        let view = cx.entity();
        let painted = view.clone();
        div()
            .id("terminal")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .on_key_down(cx.listener(Self::on_key_down))
            .on_scroll(cx.listener(Self::on_wheel))
            .on_modifiers_changed(cx.listener(Self::on_modifiers_changed))
            .when(self.link_address().is_some(), |this| this.cursor_pointer())
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let metrics = view.update(cx, |view, cx| view.layout(bounds, window, cx));
                        (
                            metrics,
                            window.insert_hitbox(bounds, HitboxBehavior::Normal),
                        )
                    },
                    move |bounds, (metrics, hitbox), window, cx| {
                        let view = painted.read(cx);
                        let (screen, focus) = (view.screen.clone(), view.focus.clone());
                        let overlay = view.overlay(window);
                        paint::screen(bounds, &metrics, &screen, overlay, window, cx);
                        painted.update(cx, |view, _| view.links.painted());
                        mouse_listeners(&painted, hitbox, window);
                        let input = ElementInputHandler::new(bounds, painted);
                        window.handle_input(&focus, input, cx);
                    },
                )
                .size_full(),
            )
    }
}

/// The listeners of an element get only what happens over it, and a button can be
/// released anywhere.
fn mouse_listeners(view: &Entity<TerminalView>, hitbox: Hitbox, window: &mut Window) {
    let (pressed, moved, released) = (view.clone(), view.clone(), view.clone());
    let (over, released_over) = (hitbox.clone(), hitbox.clone());
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble && over.is_hovered(window) {
            pressed.update(cx, |view, cx| view.on_mouse_down(event, window, cx));
        }
    });
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture {
            let hovered = hitbox.is_hovered(window);
            moved.update(cx, |view, cx| {
                view.on_mouse_move(event, hovered, window, cx)
            });
        }
    });
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture {
            let hovered = released_over.is_hovered(window);
            released.update(cx, |view, cx| view.on_mouse_up(event, hovered, window, cx));
        }
    });
}
