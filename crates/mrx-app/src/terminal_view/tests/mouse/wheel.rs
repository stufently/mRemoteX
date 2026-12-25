//! The wheel.

use super::*;

#[gpui_kit::test]
async fn the_wheel_extends_a_selection(cx: &mut TestAppContext) {
    let fixture = showing("", cx).await;
    let lines: Vec<_> = (0..200).map(|line| format!("line-{line}")).collect();
    fixture.output(&lines.join("\r\n"));
    let first = fixture.frame(cx);
    let number: usize = first["line-".len()..].parse().unwrap();
    fixture.down(MouseButton::Left, (7.8, 2.5), 1, cx);
    fixture.move_to(Some(MouseButton::Left), (0.2, 2.5), cx);
    fixture.wheel(3., Modifiers::none(), cx);
    fixture.up(MouseButton::Left, (0.2, 2.5), cx);
    let expected: Vec<_> = (number - 1..=number + 2)
        .map(|n| format!("line-{n}"))
        .collect();
    assert_eq!(copied(cx).replace("\r\n", "\n"), expected.join("\n"));
}

#[gpui_kit::test]
async fn one_notch_of_the_wheel_is_one_event_for_a_program(cx: &mut TestAppContext) {
    let fixture = showing("hello world", cx).await;
    fixture.output(DRAG);
    let notch = crate::system::wheel_lines() as f32;
    fixture.wheel(notch, Modifiers::none(), cx);
    assert_eq!(fixture.remote.take(), "\x1b[<64;5;3M");
    fixture.wheel(notch * -2., Modifiers::none(), cx);
    assert_eq!(fixture.remote.take(), "\x1b[<65;5;3M".repeat(2));
}

#[gpui_kit::test]
async fn the_wheel_moves_the_cursor_on_the_alternate_screen(cx: &mut TestAppContext) {
    let fixture = showing("", cx).await;
    fixture.output("\x1b[?1049h");
    fixture.wheel(3., Modifiers::none(), cx);
    assert_eq!(fixture.remote.take(), "\x1b[A".repeat(3));
    fixture.output("\x1b[?1h");
    fixture.wheel(-3., Modifiers::none(), cx);
    assert_eq!(fixture.remote.take(), "\x1bOB".repeat(3));
    // The mouse of a program comes first, and it can turn the arrows off.
    fixture.output(DRAG);
    let notch = crate::system::wheel_lines() as f32;
    fixture.wheel(notch, Modifiers::none(), cx);
    assert_eq!(fixture.remote.take(), "\x1b[<64;5;3M");
    fixture.output("\x1b[?1002l\x1b[?1007l");
    fixture.wheel(3., Modifiers::none(), cx);
    assert_eq!(fixture.remote.take(), "");
}

#[gpui_kit::test]
async fn shift_and_the_wheel_scroll_in_spite_of_the_program(cx: &mut TestAppContext) {
    let fixture = showing("", cx).await;
    let lines: Vec<_> = (0..200).map(|line| line.to_string()).collect();
    fixture.output(&lines.join("\r\n"));
    fixture.output(DRAG);
    let number = |line: String| line.parse::<u32>().unwrap();
    let bottom = number(fixture.frame(cx));
    fixture.wheel(3., Modifiers::shift(), cx);
    assert_eq!(number(fixture.frame(cx)), bottom - 3);
    assert_eq!(fixture.remote.take(), "");

    // The program knows nothing about the lines above its screen.
    fixture.down(MouseButton::Left, (0.5, 2.5), 1, cx);
    fixture.up(MouseButton::Left, (0.5, 2.5), cx);
    assert_eq!(fixture.remote.take(), "");
    fixture.down(MouseButton::Left, (0.5, 3.5), 1, cx);
    fixture.up(MouseButton::Left, (0.5, 3.5), cx);
    assert_eq!(fixture.remote.take(), "\x1b[<0;1;1M\x1b[<0;1;1m");
}

/// Windows can be set to a screen per notch. GPUI multiplies by that number.
#[gpui_kit::test]
async fn a_notch_of_a_whole_screen_is_a_screen(cx: &mut TestAppContext) {
    let fixture = showing("", cx).await;
    let rows = fixture.view.read_with(cx, |view, _| view.size.rows);
    fixture.output("\x1b[?1049h");
    fixture.wheel(-(u32::MAX as f32), Modifiers::none(), cx);
    let sent = fixture.remote.take();
    assert_eq!(sent.len(), "\x1b[B".len() * usize::from(rows));
    assert!(sent.starts_with("\x1b[B"));
}

/// Precise wheels and touchpads turn by parts of a line.
#[gpui_kit::test]
async fn parts_of_lines_and_of_notches_are_not_added_up(cx: &mut TestAppContext) {
    let fixture = showing("", cx).await;
    let lines: Vec<_> = (0..200).map(|line| line.to_string()).collect();
    fixture.output(&lines.join("\r\n"));
    let bottom = fixture.frame(cx);
    let part = crate::system::wheel_lines() as f32 * 0.7;

    fixture.output(DRAG);
    fixture.wheel(0.7, Modifiers::shift(), cx);
    fixture.wheel(part, Modifiers::none(), cx);
    assert_eq!(fixture.remote.take(), "", "lines, then notches");
    fixture.wheel(0.7, Modifiers::shift(), cx);
    assert_eq!(fixture.frame(cx), bottom, "notches, then lines");

    fixture.output("\x1b[?1002l\x1b[?1049h");
    fixture.wheel(0.7, Modifiers::none(), cx);
    assert_eq!(fixture.remote.take(), "", "lines, then arrows");
    fixture.wheel(0.7, Modifiers::none(), cx);
    assert_eq!(fixture.remote.take(), "\x1b[A", "arrows are added up");
    fixture.output(DRAG);
    fixture.wheel(part, Modifiers::none(), cx);
    assert_eq!(fixture.remote.take(), "", "arrows, then notches");
}
