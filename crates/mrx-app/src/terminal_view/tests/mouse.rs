//! The mouse in the window: who gets it and what goes to the clipboard.

use gpui_kit::{
    ClipboardItem, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, ScrollDelta, ScrollEvent, TestAppContext, point,
};

use super::Fixture;

const OLD: &str = "from another program";

/// The place of the pointer in cells: 2.2 is in the left half of the third column.
type Cells = (f32, f32);

/// A program that takes the mouse, with the usual encoding.
const DRAG: &str = "\x1b[?1002h\x1b[?1006h";

impl Fixture {
    fn point(&self, (col, row): Cells, cx: &TestAppContext) -> Point<Pixels> {
        let cell = self.view.read_with(cx, |view, _| view.cell);
        point(cell.width * col, cell.height * row)
    }

    fn down(&self, button: MouseButton, at: Cells, clicks: usize, cx: &TestAppContext) {
        self.down_with(Modifiers::none(), button, at, clicks, cx);
    }

    fn down_with(
        &self,
        modifiers: Modifiers,
        button: MouseButton,
        at: Cells,
        click_count: usize,
        cx: &TestAppContext,
    ) {
        self.visual(cx).simulate_event(MouseDownEvent {
            button,
            position: self.point(at, cx),
            modifiers,
            click_count,
            first_mouse: false,
        });
    }

    fn move_to(&self, held: Option<MouseButton>, at: Cells, cx: &TestAppContext) {
        self.visual(cx).simulate_event(MouseMoveEvent {
            position: self.point(at, cx),
            pressed_button: held,
            modifiers: Modifiers::none(),
        });
    }

    fn up(&self, button: MouseButton, at: Cells, cx: &TestAppContext) {
        self.visual(cx).simulate_event(MouseUpEvent {
            button,
            position: self.point(at, cx),
            modifiers: Modifiers::none(),
            click_count: 1,
        });
    }

    /// Selects with the left button.
    fn drag(&self, from: Cells, to: Cells, cx: &TestAppContext) {
        self.down(MouseButton::Left, from, 1, cx);
        self.move_to(Some(MouseButton::Left), to, cx);
        self.up(MouseButton::Left, to, cx);
    }

    /// Turns the wheel as Windows reports it: with Shift, it is a horizontal one.
    fn wheel(&self, lines: f32, modifiers: Modifiers, cx: &TestAppContext) {
        let delta = if modifiers.shift {
            point(lines, 0.)
        } else {
            point(0., lines)
        };
        self.visual(cx).simulate_event(ScrollEvent {
            position: self.point((4.5, 2.5), cx),
            delta: ScrollDelta::Lines(delta),
            modifiers,
            ..Default::default()
        });
    }

    /// The text of the first line that is drawn as selected.
    fn highlighted(&self, cx: &mut TestAppContext) -> String {
        self.frame(cx);
        self.view.read_with(cx, |view, _| {
            let runs = view.screen.lines[0].iter();
            let runs = runs.filter(|run| run.style.selected);
            runs.map(|run| run.text.as_str()).collect()
        })
    }
}

fn copied(cx: &TestAppContext) -> String {
    let text = cx.read_from_clipboard().and_then(|item| item.text());
    text.unwrap_or_default()
}

/// A terminal that shows this, and a clipboard with something else.
async fn showing(output: &str, cx: &mut TestAppContext) -> Fixture {
    let fixture = Fixture::new(cx).await;
    fixture.output(output);
    fixture.frame(cx);
    cx.write_to_clipboard(ClipboardItem::new_string(OLD.into()));
    fixture
}

#[gpui_kit::test]
async fn selected_text_is_copied_when_the_button_is_released(cx: &mut TestAppContext) {
    let fixture = showing("hello world\r\nsecond", cx).await;
    fixture.down(MouseButton::Left, (0.2, 0.5), 1, cx);
    fixture.move_to(Some(MouseButton::Left), (4.8, 0.5), cx);
    assert_eq!(fixture.highlighted(cx), "hello");
    assert_eq!(copied(cx), OLD, "the button is still held");
    fixture.up(MouseButton::Left, (4.8, 0.5), cx);
    assert_eq!(copied(cx), "hello");

    // Backwards, over two lines.
    fixture.drag((2.8, 1.5), (6.2, 0.5), cx);
    assert_eq!(copied(cx).replace("\r\n", "\n"), "world\nsec");
    assert_eq!(fixture.remote.take(), "", "nothing is for the program");
}

#[gpui_kit::test]
async fn a_click_leaves_the_clipboard_alone(cx: &mut TestAppContext) {
    let fixture = showing("hello world", cx).await;
    fixture.drag((0.2, 0.5), (4.8, 0.5), cx);
    cx.write_to_clipboard(ClipboardItem::new_string(OLD.into()));
    // A hand is never quite still: this crosses the middle of the cell.
    fixture.drag((2.4, 0.5), (2.6, 0.5), cx);
    assert_eq!(copied(cx), OLD);
    assert_eq!(fixture.highlighted(cx), "", "the click drops the selection");
    fixture.drag((2.4, 0.5), (3.6, 0.5), cx);
    assert_eq!(copied(cx), "lo");
}

#[gpui_kit::test]
async fn more_clicks_take_a_word_and_a_line(cx: &mut TestAppContext) {
    let fixture = showing("ls /var/log\r\n", cx).await;
    for (clicks, text) in [(2, "/var/log"), (3, "ls /var/log"), (5, "/var/log")] {
        fixture.down(MouseButton::Left, (5.5, 0.5), clicks, cx);
        fixture.up(MouseButton::Left, (5.5, 0.5), cx);
        assert_eq!(copied(cx), text, "{clicks} clicks");
    }
    fixture.down(MouseButton::Left, (5.5, 0.5), 2, cx);
    fixture.move_to(Some(MouseButton::Left), (0.5, 0.5), cx);
    fixture.up(MouseButton::Left, (0.5, 0.5), cx);
    assert_eq!(copied(cx), "ls /var/log");
}

#[gpui_kit::test]
async fn copy_keys_copy_again(cx: &mut TestAppContext) {
    let fixture = showing("hello world", cx).await;
    assert_eq!(fixture.press(&["ctrl-shift-c"], cx), "");
    assert_eq!(copied(cx), OLD, "nothing is selected");
    fixture.drag((0.2, 0.5), (4.8, 0.5), cx);
    for key in ["ctrl-shift-c", "ctrl-shift-с"] {
        cx.write_to_clipboard(ClipboardItem::new_string(OLD.into()));
        assert_eq!(fixture.press(&[key], cx), "", "{key}");
        assert_eq!(copied(cx), "hello", "{key}");
    }
    cx.write_to_clipboard(ClipboardItem::new_string(OLD.into()));
    assert_eq!(fixture.press(&["ctrl-c"], cx), "\x03");
    assert_eq!(copied(cx), OLD, "Ctrl+C is for the program");
}

#[gpui_kit::test]
async fn typing_drops_the_selection(cx: &mut TestAppContext) {
    let fixture = showing("hello world", cx).await;
    fixture.drag((0.2, 0.5), (4.8, 0.5), cx);
    assert_eq!(fixture.highlighted(cx), "hello");
    fixture.press(&["enter"], cx);
    assert_eq!(fixture.highlighted(cx), "");
}

#[gpui_kit::test]
async fn selection_stays_with_its_text_while_output_runs(cx: &mut TestAppContext) {
    let fixture = showing("", cx).await;
    let rows = fixture.view.read_with(cx, |view, _| view.size.rows);
    let lines: Vec<_> = (0..rows).map(|line| format!("line-{line}")).collect();
    fixture.output(&lines.join("\r\n"));
    fixture.frame(cx);
    fixture.down(MouseButton::Left, (0.2, 5.5), 1, cx);
    fixture.move_to(Some(MouseButton::Left), (3.8, 5.5), cx);
    fixture.output("\r\nmore\r\nmore");
    fixture.frame(cx);
    // The pointer has not moved, the text has: this is two lines further down.
    fixture.move_to(Some(MouseButton::Left), (5.8, 5.5), cx);
    fixture.output("\r\nmore");
    fixture.up(MouseButton::Left, (5.8, 5.5), cx);
    let text = copied(cx).replace("\r\n", "\n");
    assert_eq!(text, "line-5\nline-6\nline-7");
}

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

#[gpui_kit::test]
async fn one_notch_of_the_wheel_is_one_event_for_a_program(cx: &mut TestAppContext) {
    let fixture = showing("hello world", cx).await;
    fixture.output(DRAG);
    fixture.wheel(3., Modifiers::none(), cx);
    assert_eq!(fixture.remote.take(), "\x1b[<64;5;3M");
    fixture.wheel(-6., Modifiers::none(), cx);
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
    fixture.wheel(3., Modifiers::none(), cx);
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
