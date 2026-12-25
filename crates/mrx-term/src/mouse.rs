//! The mouse as the bytes a terminal sends to a program that asks for it.

use crate::model::InputMode;

/// Which mouse events the program asks for.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum MouseMode {
    #[default]
    Off,
    /// Buttons and the wheel (mode 1000).
    Click,
    /// Also movement while a button is held (mode 1002).
    Drag,
    /// All movement (mode 1003).
    Motion,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MouseAction {
    Press(MouseButton),
    Release(MouseButton),
    /// The pointer is in another cell, perhaps with a button held.
    Move(Option<MouseButton>),
    WheelUp,
    WheelDown,
}

/// The cell is counted from 0.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MouseEvent {
    pub action: MouseAction,
    pub col: u16,
    pub row: u16,
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
}

/// Bytes for a mouse event as xterm sends them. `None`: the program did not ask for
/// this event, or its encoding has no way to name the cell.
pub fn encode_mouse(event: &MouseEvent, mode: InputMode) -> Option<Vec<u8>> {
    let wanted = match (event.action, mode.mouse) {
        (_, MouseMode::Off) => false,
        (MouseAction::Move(None), asked) => asked == MouseMode::Motion,
        (MouseAction::Move(Some(_)), asked) => asked != MouseMode::Click,
        _ => true,
    };
    if !wanted {
        return None;
    }
    let modifiers = 4 * u8::from(event.shift) + 8 * u8::from(event.alt) + 16 * u8::from(event.ctrl);
    let (col, row) = (u32::from(event.col) + 1, u32::from(event.row) + 1);
    let released = matches!(event.action, MouseAction::Release(_));
    if mode.sgr_mouse {
        let code = code(event.action) + modifiers;
        let end = if released { 'm' } else { 'M' };
        return Some(format!("\x1b[<{code};{col};{row}{end}").into_bytes());
    }
    // The old encodings do not say which button was released.
    let code = if released {
        NO_BUTTON
    } else {
        code(event.action)
    } + modifiers;
    // The largest number that one byte or two bytes of UTF-8 can name.
    let limit = if mode.utf8_mouse { 0x7ff } else { 0xff } - OFFSET;
    let (col, row) = match released {
        // Better in a wrong cell than a button that stays held.
        true => (col.min(limit), row.min(limit)),
        false if col > limit || row > limit => return None,
        false => (col, row),
    };
    let mut output = b"\x1b[M".to_vec();
    for number in [code.into(), col, row] {
        push_number(&mut output, number + OFFSET, mode.utf8_mouse);
    }
    Some(output)
}

const NO_BUTTON: u8 = 3;
/// Added to every number in the old encodings, so that none is a control character.
const OFFSET: u32 = 32;

fn code(action: MouseAction) -> u8 {
    let button = |button| match button {
        MouseButton::Left => 0,
        MouseButton::Middle => 1,
        MouseButton::Right => 2,
    };
    match action {
        MouseAction::Press(pressed) | MouseAction::Release(pressed) => button(pressed),
        MouseAction::Move(held) => 32 + held.map_or(NO_BUTTON, button),
        MouseAction::WheelUp => 64,
        MouseAction::WheelDown => 65,
    }
}

/// One byte, or one character of UTF-8.
fn push_number(output: &mut Vec<u8>, number: u32, utf8: bool) {
    match char::from_u32(number) {
        Some(c) if utf8 => output.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
        _ => output.push(number as u8),
    }
}
