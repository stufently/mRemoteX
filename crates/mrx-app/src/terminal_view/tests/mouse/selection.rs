//! Selecting and copying.

use super::*;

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
    assert_eq!(copied(cx), "ll");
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
