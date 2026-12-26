//! Buttons and movement of the mouse: selecting text, or events for the program.
//!
//! The press decides who gets the button until it is released.

use gpui_kit::{
    Context, Modifiers, MouseButton as Button, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Window,
};
use mrx_term::{MouseAction, MouseButton, MouseEvent, MouseMode, encode_mouse};

use super::TerminalView;
use super::selection::Selecting;
use crate::settings;

/// A cell of the window and a half of it.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Place {
    pub(super) col: u16,
    pub(super) row: u16,
    pub(super) right_half: bool,
}

impl Place {
    pub(super) fn same_cell(self, other: Self) -> bool {
        (self.col, self.row) == (other.col, other.row)
    }
}

#[derive(Default)]
pub(super) struct Mouse {
    /// Where the last event was.
    pub(super) last: Place,
    /// Buttons that the program believes to be held, the newest at the end.
    reported: Vec<MouseButton>,
    pub(super) selecting: Option<Selecting>,
    /// The model may have a selection.
    pub(super) selected: bool,
}

impl TerminalView {
    /// The nearest cell, also for a position outside the terminal.
    pub(super) fn place(&self, position: Point<Pixels>) -> Place {
        let position = position - self.origin;
        let cell = |distance: Pixels, size: Pixels, count: u16| {
            // A conversion from a float stops at the limits, and NaN is 0.
            let halves = (distance / size * 2.) as u32;
            let last = u32::from(count) * 2 - 1;
            let half = if distance < Pixels::ZERO {
                0
            } else {
                halves.min(last)
            };
            ((half / 2) as u16, half % 2 == 1)
        };
        let (col, right_half) = cell(position.x, self.cell.width, self.size.cols);
        let (row, _) = cell(position.y, self.cell.height, self.size.rows);
        Place {
            col,
            row,
            right_half,
        }
    }

    pub(super) fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(button) = known_button(event.button) else {
            return;
        };
        self.focus.focus(window, cx);
        let place = self.place(event.position);
        self.mouse.last = place;
        let (mode, scrolled) = {
            let model = self.shared.model.lock();
            (model.input_mode(), model.scrolled_lines())
        };
        if mode.mouse != MouseMode::Off && !event.modifiers.shift {
            self.clear_selection();
            // The program knows nothing about the lines above its screen.
            if usize::from(place.row) >= scrolled {
                self.release(button, place, event.modifiers);
                if self.report(MouseAction::Press(button), place, event.modifiers) {
                    self.mouse.reported.push(button);
                }
            }
            return;
        }
        match button {
            MouseButton::Left => self.select(event.click_count, place),
            MouseButton::Right if settings::current(cx).right_click_pastes => {
                self.paste_clipboard(window, cx);
            }
            MouseButton::Right | MouseButton::Middle => {}
        }
    }

    /// `hovered`: the pointer is over the terminal and nothing covers it.
    pub(super) fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        hovered: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let place = self.place(event.position);
        let held = self.mouse.reported.last().copied();
        if event.pressed_button.is_none() && (held.is_some() || self.mouse.selecting.is_some()) {
            // The release went to another window.
            self.finish_selection(place, window, cx);
            self.release_all(place, event.modifiers);
            return;
        }
        let last = self.mouse.last;
        self.extend_selection(place);
        self.mouse.last = place;
        if last.same_cell(place) {
            return;
        }
        let free = hovered && event.pressed_button.is_none() && !event.modifiers.shift;
        if held.is_some() || free {
            self.report(MouseAction::Move(held), place, event.modifiers);
        }
    }

    pub(super) fn on_mouse_up(
        &mut self,
        event: &MouseUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let place = self.place(event.position);
        if event.button == Button::Left {
            self.finish_selection(place, window, cx);
        }
        if let Some(button) = known_button(event.button) {
            self.release(button, place, event.modifiers);
        }
    }

    /// The keyboard input goes somewhere else, and the release of a button may too.
    pub(super) fn on_blur(&mut self, cx: &mut Context<Self>) {
        self.mouse.selecting = None;
        self.release_all(self.mouse.last, Modifiers::none());
        if !self.preedit.is_empty() {
            self.preedit.clear();
            cx.notify();
        }
    }

    /// Sends an event if the program asked for it, and tells if it did. The view does
    /// not scroll down.
    pub(super) fn report(&self, action: MouseAction, place: Place, modifiers: Modifiers) -> bool {
        let model = self.shared.model.lock();
        let (mode, scrolled) = (model.input_mode(), model.scrolled_lines());
        drop(model);
        let event = MouseEvent {
            action,
            col: place.col,
            row: place
                .row
                .saturating_sub(scrolled.try_into().unwrap_or(u16::MAX)),
            shift: modifiers.shift,
            alt: modifiers.alt,
            ctrl: modifiers.control,
        };
        let bytes = encode_mouse(&event, mode);
        let sent = bytes.is_some();
        if let Some(bytes) = bytes {
            self.session.send(bytes);
        }
        sent
    }

    fn release(&mut self, button: MouseButton, place: Place, modifiers: Modifiers) {
        if let Some(index) = self.mouse.reported.iter().position(|held| *held == button) {
            self.mouse.reported.remove(index);
            self.mouse.last = place;
            self.report(MouseAction::Release(button), place, modifiers);
        }
    }

    fn release_all(&mut self, place: Place, modifiers: Modifiers) {
        while let Some(button) = self.mouse.reported.last().copied() {
            self.release(button, place, modifiers);
        }
    }
}

fn known_button(button: Button) -> Option<MouseButton> {
    match button {
        Button::Left => Some(MouseButton::Left),
        Button::Middle => Some(MouseButton::Middle),
        Button::Right => Some(MouseButton::Right),
        Button::Navigate(_) => None,
    }
}
