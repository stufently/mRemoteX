//! The wheel scrolls, or goes to the program.

use std::sync::atomic::Ordering;

use gpui_kit::{Context, ScrollDelta, ScrollEvent, Window};
use mrx_term::{InputMode, KeyPress, MouseAction, MouseMode, encode_key};

use super::TerminalView;
use crate::system;

impl TerminalView {
    pub(super) fn on_wheel(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let (delta, line) = match event.delta {
            ScrollDelta::Lines(delta) => (delta, 1.),
            ScrollDelta::Pixels(delta) => (delta.map(f32::from), f32::from(self.cell.height)),
        };
        let shift = event.modifiers.shift;
        // On Windows a wheel turned with Shift is a horizontal one.
        let distance = if shift && delta.y == 0. {
            delta.x
        } else {
            delta.y
        };
        let lines = distance / line;
        // A screen at most: a notch can be set to four billion lines, which means that.
        let limit = f32::from(self.size.rows);
        let mode = self.current_mode();
        if mode.mouse != MouseMode::Off && !shift {
            let notches = lines / system::wheel_lines() as f32;
            let notches = self.wheel.turn(Unit::Notches, notches.clamp(-limit, limit));
            let action = if notches > 0 {
                MouseAction::WheelUp
            } else {
                MouseAction::WheelDown
            };
            let place = self.place(event.position);
            for _ in 0..notches.unsigned_abs() {
                self.report(action, place, event.modifiers);
            }
            return;
        }
        let arrows = mode.alternate_scroll && !shift;
        let unit = if arrows { Unit::Arrows } else { Unit::Lines };
        let lines = self.wheel.turn(unit, lines.clamp(-limit, limit));
        if lines == 0 {
            return;
        }
        if arrows {
            self.session.send(cursor_keys(lines, mode));
            return;
        }
        self.scrolled_back |= lines > 0;
        self.scroll(lines);
        self.extend_after_scrolling();
    }

    pub(super) fn scroll(&mut self, lines: i32) {
        self.shared.model.lock().scroll_lines(lines);
        self.shared.dirty.store(true, Ordering::Release);
    }
}

/// What the cursor keys send: programs such as `less` have no scrollback here.
fn cursor_keys(lines: i32, mode: InputMode) -> Vec<u8> {
    let press = KeyPress {
        key: if lines > 0 { "up" } else { "down" },
        key_char: None,
        ctrl: false,
        alt: false,
        shift: false,
    };
    let key = encode_key(&press, mode).unwrap_or_default();
    key.repeat(lines.unsigned_abs() as usize)
}

/// What the wheel counts.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Unit {
    /// Lines that the view scrolls.
    #[default]
    Lines,
    /// Cursor keys for the program.
    Arrows,
    /// Events for the program.
    Notches,
}

/// Collects parts of a line from precise wheels and touchpads.
#[derive(Default)]
pub(super) struct Wheel {
    unit: Unit,
    rest: f32,
}

impl Wheel {
    /// Whole units to scroll. Positive is towards older lines.
    pub(super) fn turn(&mut self, unit: Unit, amount: f32) -> i32 {
        // Half a line is not half a notch.
        if unit != self.unit {
            *self = Self { unit, rest: 0. };
        }
        let total = self.rest + amount;
        if !total.is_finite() {
            return 0;
        }
        self.rest = total.fract();
        total as i32
    }
}
