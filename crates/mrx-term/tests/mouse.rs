use mrx_term::MouseButton::{Left, Middle, Right};
use mrx_term::{
    GridSize, InputMode, MouseAction, MouseButton, MouseEvent, MouseMode, Offers, TerminalModel,
    encode_mouse,
};

fn sgr(mouse: MouseMode) -> InputMode {
    InputMode {
        mouse,
        sgr_mouse: true,
        ..InputMode::default()
    }
}

/// The oldest encoding, for programs that ask for no other.
fn x10(mouse: MouseMode) -> InputMode {
    InputMode {
        mouse,
        ..InputMode::default()
    }
}

fn utf8(mouse: MouseMode) -> InputMode {
    InputMode {
        mouse,
        utf8_mouse: true,
        ..InputMode::default()
    }
}

fn event(action: MouseAction, col: u16, row: u16) -> MouseEvent {
    MouseEvent {
        action,
        col,
        row,
        shift: false,
        alt: false,
        ctrl: false,
    }
}

fn press(button: MouseButton, col: u16, row: u16) -> MouseEvent {
    event(MouseAction::Press(button), col, row)
}

fn release(button: MouseButton, col: u16, row: u16) -> MouseEvent {
    event(MouseAction::Release(button), col, row)
}

fn moved(button: Option<MouseButton>, col: u16, row: u16) -> MouseEvent {
    event(MouseAction::Move(button), col, row)
}

fn wheel_up(col: u16, row: u16) -> MouseEvent {
    event(MouseAction::WheelUp, col, row)
}

fn ctrl(event: MouseEvent) -> MouseEvent {
    MouseEvent {
        ctrl: true,
        ..event
    }
}

#[test]
fn sgr_reports() {
    let m = sgr(MouseMode::Drag);
    let sent = |event: &MouseEvent| encode_mouse(event, m);
    assert_eq!(sent(&press(Left, 0, 0)), Some(b"\x1b[<0;1;1M".to_vec()));
    assert_eq!(sent(&press(Middle, 0, 0)), Some(b"\x1b[<1;1;1M".to_vec()));
    assert_eq!(
        sent(&release(Left, 299, 9)),
        Some(b"\x1b[<0;300;10m".to_vec())
    );
    assert_eq!(sent(&wheel_up(4, 2)), Some(b"\x1b[<64;5;3M".to_vec()));
    assert_eq!(
        sent(&event(MouseAction::WheelDown, 4, 2)),
        Some(b"\x1b[<65;5;3M".to_vec())
    );
    assert_eq!(
        sent(&ctrl(press(Right, 0, 0))),
        Some(b"\x1b[<18;1;1M".to_vec())
    );
    assert_eq!(
        sent(&moved(Some(Left), 1, 1)),
        Some(b"\x1b[<32;2;2M".to_vec())
    );
}

#[test]
fn every_modifier_has_its_bit() {
    let mut event = press(Left, 0, 0);
    event.shift = true;
    let sent = |event: &MouseEvent| encode_mouse(event, sgr(MouseMode::Click)).unwrap();
    assert_eq!(sent(&event), b"\x1b[<4;1;1M");
    event.alt = true;
    assert_eq!(sent(&event), b"\x1b[<12;1;1M");
    event.ctrl = true;
    assert_eq!(sent(&event), b"\x1b[<28;1;1M");
}

#[test]
fn old_encoding_stops_at_column_223() {
    let sent = |event: &MouseEvent| encode_mouse(event, x10(MouseMode::Click));
    assert_eq!(sent(&press(Left, 0, 0)), Some(b"\x1b[M !!".to_vec()));
    assert_eq!(
        sent(&press(Left, 222, 222)),
        Some(b"\x1b[M \xff\xff".to_vec())
    );
    assert_eq!(sent(&press(Left, 223, 0)), None);
    assert_eq!(sent(&press(Left, 0, 223)), None);
}

/// The old encodings do not say which button it was.
#[test]
fn old_release_names_no_button() {
    for button in [Left, Middle, Right] {
        let sent = encode_mouse(&release(button, 0, 0), x10(MouseMode::Click));
        assert_eq!(sent, Some(b"\x1b[M#!!".to_vec()));
    }
    let sent = encode_mouse(&ctrl(release(Left, 0, 0)), utf8(MouseMode::Click));
    assert_eq!(sent, Some(b"\x1b[M3!!".to_vec()));
}

/// Otherwise the program would think that the button is still held.
#[test]
fn a_release_is_not_lost_in_a_wide_window() {
    let sent = |mode| encode_mouse(&release(Left, 5_000, 300), mode);
    let click = MouseMode::Click;
    assert_eq!(sent(x10(click)), Some(b"\x1b[M#\xff\xff".to_vec()));
    let utf8_sent = "\x1b[M#\u{7ff}\u{14d}".as_bytes().to_vec();
    assert_eq!(sent(utf8(click)), Some(utf8_sent));
}

#[test]
fn utf8_encoding_reaches_further() {
    let sent = |col| encode_mouse(&press(Left, col, 0), utf8(MouseMode::Click));
    assert_eq!(sent(94), Some(b"\x1b[M \x7f!".to_vec()));
    assert_eq!(sent(95), Some("\x1b[M \u{80}!".as_bytes().to_vec()));
    assert_eq!(sent(2014), Some("\x1b[M \u{7ff}!".as_bytes().to_vec()));
    assert_eq!(sent(2015), None);
}

#[test]
fn movement_is_sent_only_when_asked() {
    let (still, drag) = (moved(None, 1, 1), moved(Some(Left), 1, 1));
    assert_eq!(encode_mouse(&still, sgr(MouseMode::Drag)), None);
    assert_eq!(encode_mouse(&still, sgr(MouseMode::Click)), None);
    assert_eq!(encode_mouse(&drag, sgr(MouseMode::Click)), None);
    let sent = encode_mouse(&still, sgr(MouseMode::Motion));
    assert_eq!(sent, Some(b"\x1b[<35;2;2M".to_vec()));
    assert!(encode_mouse(&drag, sgr(MouseMode::Motion)).is_some());
    for event in [press(Left, 0, 0), release(Left, 0, 0), wheel_up(0, 0), drag] {
        assert_eq!(encode_mouse(&event, InputMode::default()), None);
    }
}

#[test]
fn programs_choose_the_mode() {
    let mut t = TerminalModel::new(GridSize::new(80, 24), 100, Offers::default());
    let mut after = |output: &str| {
        t.feed(output.as_bytes());
        t.input_mode()
    };
    assert_eq!(after("").mouse, MouseMode::Off);
    assert_eq!(after("\x1b[?1000h").mouse, MouseMode::Click);
    assert_eq!(after("\x1b[?1002h").mouse, MouseMode::Drag);
    assert_eq!(after("\x1b[?1003h").mouse, MouseMode::Motion);
    let mode = after("\x1b[?1005h");
    assert!(mode.utf8_mouse && !mode.sgr_mouse);
    let mode = after("\x1b[?1006h");
    assert!(mode.sgr_mouse && !mode.utf8_mouse);
    let mode = after("\x1b[?1003l\x1b[?1006l");
    assert_eq!((mode.mouse, mode.sgr_mouse), (MouseMode::Off, false));
}

/// Only where the wheel has nothing to scroll.
#[test]
fn the_wheel_sends_arrows_only_on_the_alternate_screen() {
    let mut t = TerminalModel::new(GridSize::new(80, 24), 100, Offers::default());
    let mut after = |output: &str| {
        t.feed(output.as_bytes());
        t.input_mode().alternate_scroll
    };
    assert!(!after(""));
    assert!(after("\x1b[?1049h"));
    assert!(!after("\x1b[?1007l"));
    assert!(after("\x1b[?1007h"));
    assert!(!after("\x1b[?1049l"));
}
