//! Programs that ask for the mouse.

use super::*;

#[gpui_kit::test]
async fn a_program_gets_the_mouse_if_it_asks(cx: &mut TestAppContext) {
    let fixture = showing("hello world", cx).await;
    // No frame is drawn: the mode of this moment counts.
    fixture.output(DRAG);
    let left = Some(MouseButton::Left);
    fixture.move_to(None, (1.5, 1.5), cx);
    assert_eq!(fixture.remote.take(), "", "no button is held");
    fixture.down(MouseButton::Left, (2.2, 1.5), 1, cx);
    assert_eq!(fixture.remote.take(), "\x1b[<0;3;2M");
    fixture.move_to(left, (2.8, 1.2), cx);
    assert_eq!(fixture.remote.take(), "", "the same cell");
    fixture.move_to(left, (3.1, 1.2), cx);
    assert_eq!(fixture.remote.take(), "\x1b[<32;4;2M");
    fixture.up(MouseButton::Left, (3.1, 1.2), cx);
    assert_eq!(fixture.remote.take(), "\x1b[<0;4;2m");

    for (button, number) in [(MouseButton::Middle, 1), (MouseButton::Right, 2)] {
        fixture.down(button, (0.5, 0.5), 1, cx);
        fixture.up(button, (0.5, 0.5), cx);
        let expected = format!("\x1b[<{number};1;1M\x1b[<{number};1;1m");
        assert_eq!(fixture.remote.take(), expected, "{button:?}");
    }
    assert_eq!(copied(cx), OLD);
    assert_eq!(fixture.highlighted(cx), "");

    fixture.output("\x1b[?1003h");
    fixture.move_to(None, (4.5, 0.5), cx);
    fixture.move_to(None, (4.7, 0.5), cx);
    assert_eq!(fixture.remote.take(), "\x1b[<35;5;1M");
    fixture.output("\x1b[?1003l");
    fixture.move_to(None, (5.5, 0.5), cx);
    fixture.down(MouseButton::Middle, (0.5, 0.5), 1, cx);
    fixture.up(MouseButton::Middle, (0.5, 0.5), cx);
    assert_eq!(fixture.remote.take(), "");
}

#[gpui_kit::test]
async fn shift_takes_the_mouse_back(cx: &mut TestAppContext) {
    let fixture = showing("hello world", cx).await;
    fixture.output(DRAG);
    let shift = Modifiers::shift();
    fixture.down_with(shift, MouseButton::Left, (0.2, 0.5), 1, cx);
    // The one who gets the press gets the rest, also if Shift is released first.
    fixture.move_to(Some(MouseButton::Left), (4.8, 0.5), cx);
    fixture.up(MouseButton::Left, (4.8, 0.5), cx);
    assert_eq!(fixture.remote.take(), "");
    assert_eq!(copied(cx), "hello");

    fixture.down_with(shift, MouseButton::Right, (0.2, 0.5), 1, cx);
    fixture.up(MouseButton::Right, (0.2, 0.5), cx);
    assert_eq!(fixture.remote.take(), "hello");
}

#[gpui_kit::test]
async fn a_button_released_outside_is_released(cx: &mut TestAppContext) {
    let fixture = showing("hello world\r\nsecond", cx).await;
    let left = Some(MouseButton::Left);
    fixture.down(MouseButton::Left, (6.2, 0.5), 1, cx);
    fixture.move_to(left, (5_000., -40.), cx);
    fixture.up(MouseButton::Left, (5_000., -40.), cx);
    assert_eq!(copied(cx), "world");

    fixture.output(DRAG);
    let size = fixture.view.read_with(cx, |view, _| view.size);
    fixture.down(MouseButton::Left, (1.5, 1.5), 1, cx);
    fixture.move_to(left, (-7., -7.), cx);
    assert_eq!(fixture.remote.take(), "\x1b[<0;2;2M\x1b[<32;1;1M");
    fixture.up(MouseButton::Left, (5_000., 5_000.), cx);
    let corner = format!("\x1b[<0;{};{}m", size.cols, size.rows);
    assert_eq!(fixture.remote.take(), corner);
    fixture.move_to(None, (3.5, 1.5), cx);
    assert_eq!(fixture.remote.take(), "");
}

/// The connection of tmux was cut, and nobody has turned anything off.
#[gpui_kit::test]
async fn a_new_screen_has_nothing_of_the_last_program(cx: &mut TestAppContext) {
    let fixture = showing("before", cx).await;
    fixture.output("\x1b[?1049h\x1b[?2004h\x1b[?1hold tmux\x1b]2;half a tit");
    fixture.output(DRAG);
    fixture.shared.new_screen();
    fixture.output("new");
    assert_eq!(fixture.frame(cx), "new");
    fixture.down(MouseButton::Left, (1.5, 0.5), 1, cx);
    fixture.up(MouseButton::Left, (1.5, 0.5), cx);
    assert_eq!(fixture.remote.take(), "");
    cx.write_to_clipboard(ClipboardItem::new_string("pasted".into()));
    assert_eq!(fixture.press(&["shift-insert", "up"], cx), "pasted\x1b[A");
    // The other screen of the last program is gone, and the first one is in the scrollback.
    let model = fixture.shared.model.lock();
    assert_eq!(model.input_mode(), mrx_term::InputMode::default());
    assert!(model.history_len() > 0);
}

/// Windows sends no release if another window has taken the mouse.
#[gpui_kit::test]
async fn a_lost_release_is_noticed(cx: &mut TestAppContext) {
    let fixture = showing("hello world", cx).await;
    fixture.output(DRAG);
    fixture.down(MouseButton::Left, (1.5, 0.5), 1, cx);
    fixture.remote.take();
    fixture.move_to(None, (3.5, 0.5), cx);
    assert_eq!(fixture.remote.take(), "\x1b[<0;4;1m");
    fixture.move_to(None, (4.5, 0.5), cx);
    assert_eq!(fixture.remote.take(), "");
}

#[gpui_kit::test]
async fn a_held_button_is_released_with_the_focus(cx: &mut TestAppContext) {
    for other_program in [false, true] {
        let fixture = showing("hello world", cx).await;
        fixture.output(DRAG);
        fixture.down(MouseButton::Left, (1.5, 0.5), 1, cx);
        fixture.move_to(Some(MouseButton::Left), (3.5, 0.5), cx);
        fixture.remote.take();
        if other_program {
            fixture.visual(cx).deactivate_window();
        } else {
            fixture.update(cx, |_, window, cx| window.blur(cx));
        }
        assert_eq!(fixture.remote.take(), "\x1b[<0;4;1m");
        fixture.move_to(Some(MouseButton::Left), (5.5, 0.5), cx);
        fixture.up(MouseButton::Left, (5.5, 0.5), cx);
        assert_eq!(fixture.remote.take(), "", "it is released already");
    }
}

/// It began outside, for example on the edge between two panes.
#[gpui_kit::test]
async fn a_foreign_drag_is_not_reported(cx: &mut TestAppContext) {
    let fixture = showing("hello world", cx).await;
    fixture.output("\x1b[?1003h\x1b[?1006h");
    fixture.down(MouseButton::Left, (5_000., 0.5), 1, cx);
    fixture.move_to(Some(MouseButton::Left), (3.5, 0.5), cx);
    fixture.up(MouseButton::Left, (3.5, 0.5), cx);
    assert_eq!(fixture.remote.take(), "");
}
