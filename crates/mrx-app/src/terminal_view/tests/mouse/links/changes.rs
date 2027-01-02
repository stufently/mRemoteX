//! The screen changes between the look, the press and the release.

use std::rc::Rc;

use gpui_kit::PlatformInput;

use super::*;
use crate::terminal_view::TerminalView;

impl Fixture {
    /// The pointer comes and clicks before another frame is drawn.
    fn click_at_once(
        &self,
        at: Cells,
        before: impl FnOnce(&mut TerminalView),
        cx: &mut TestAppContext,
    ) {
        let position = self.point(at, cx);
        let (button, modifiers, click_count) = (LEFT, ctrl(), 1);
        self.update(cx, |view, window, cx| {
            view.update(cx, |view, _| before(view));
            for event in [
                PlatformInput::MouseMove(MouseMoveEvent {
                    position,
                    pressed_button: None,
                    modifiers,
                }),
                PlatformInput::MouseDown(MouseDownEvent {
                    button,
                    position,
                    modifiers,
                    click_count,
                    first_mouse: false,
                }),
                PlatformInput::MouseUp(MouseUpEvent {
                    button,
                    position,
                    modifiers,
                    click_count,
                }),
            ] {
                window.dispatch_event(event, cx);
            }
        });
    }
}

/// The server can change the text at any moment, also between the look and the click.
#[gpui_kit::test]
async fn only_what_was_drawn_is_opened(cx: &mut TestAppContext) {
    let fixture = with_link(cx).await;
    fixture.hover((6.5, 0.5), cx);
    fixture.output("\x1b[Hsee https://evil.example/");
    // The new text is in the copy for the next frame, and the last frame has the old one.
    fixture.click_at_once((6.5, 0.5), TerminalView::refresh, cx);
    assert_eq!(cx.opened_url(), None);

    let fixture = with_link(cx).await;
    fixture.hover((6.5, 0.5), cx);
    // No frame is drawn after it.
    fixture.output("\x1b[Hsee https://evil.example/");
    fixture.click_link((6.5, 0.5), cx);
    assert_eq!(cx.opened_url().as_deref(), Some(LINK));
}

#[gpui_kit::test]
async fn an_address_that_changes_under_the_click_is_not_opened(cx: &mut TestAppContext) {
    let fixture = with_link(cx).await;
    fixture.hover((6.5, 0.5), cx);
    fixture.down_with(ctrl(), LEFT, (6.5, 0.5), 1, cx);
    fixture.output("\x1b[Hsee https://evil.example/");
    fixture.frame(cx);
    let shown = fixture.underlined(cx).unwrap();
    assert_eq!(shown.1, "https://evil.example/");
    fixture.up_with(ctrl(), (6.5, 0.5), cx);
    assert_eq!(cx.opened_url(), None);

    // The same address in the same cells, but now the text names another one.
    let marked = |text: &str| format!("\x1b[H\x1b]8;;https://evil.example/\x07{text}\x1b]8;;\x07");
    fixture.output(&marked("click me"));
    fixture.frame(cx);
    fixture.hover((2.5, 0.5), cx);
    fixture.down_with(ctrl(), LEFT, (2.5, 0.5), 1, cx);
    let before = fixture.underlined(cx);
    fixture.output(&marked("bank.com"));
    fixture.frame(cx);
    assert!(before.is_some() && fixture.underlined(cx) == before);
    fixture.up_with(ctrl(), (2.5, 0.5), cx);
    assert!(cx.opened_url().is_none() && !fixture.asks(cx));
}

/// The output of an agent moves the text between the press and the release.
#[gpui_kit::test]
async fn a_click_counts_for_the_link_that_was_pressed(cx: &mut TestAppContext) {
    // Another row, two cells to the right, nothing at all, and only another row is new.
    for change in [
        "\x1b[H\x1b[L",
        "\x1b[H\x1b[2@",
        "\x1b[H\x1b[2K",
        "\x1b[5;1H12s",
    ] {
        let fixture = with_link(cx).await;
        fixture.hover((6.5, 0.5), cx);
        fixture.down_with(ctrl(), LEFT, (6.5, 0.5), 1, cx);
        fixture.output(change);
        fixture.frame(cx);
        fixture.up_with(ctrl(), (6.5, 0.5), cx);
        assert_eq!(cx.opened_url().as_deref(), Some(LINK), "{change:?}");
    }
}

/// All of it comes before the next frame, so nobody has seen the address.
#[gpui_kit::test]
async fn a_link_must_be_seen_first(cx: &mut TestAppContext) {
    let fixture = with_link(cx).await;
    fixture.click_link((6.5, 0.5), cx);
    assert_eq!(cx.opened_url(), None, "the pointer was not there");

    fixture.move_to(None, (0.5, 5.5), cx);
    // The output of before is on the screen, so only the frame with the link is missing.
    fixture.frame(cx);
    fixture.click_at_once((6.5, 0.5), |_| {}, cx);
    assert_eq!(cx.opened_url(), None);
}

#[gpui_kit::test]
async fn the_link_is_of_the_line_that_is_scrolled_to(cx: &mut TestAppContext) {
    let fixture = showing("", cx).await;
    let lines: Vec<_> = (0..200)
        .map(|line| format!("https://example.com/{line}"))
        .collect();
    fixture.output(&lines.join("\r\n"));
    fixture.frame(cx);
    fixture.hover((4.5, 0.5), cx);
    let below = fixture.underlined(cx).unwrap().1;
    // The pointer stays.
    fixture.wheel(3., Modifiers::none(), cx);
    let first = fixture.frame(cx);
    assert_ne!(first, below);
    assert_eq!(fixture.underlined(cx).unwrap().1, first);
    fixture.click_link((4.5, 0.5), cx);
    assert_eq!(cx.opened_url(), Some(first));
}

/// A copy of the screen for each cell under the pointer would be drawn past the limit of frames.
#[gpui_kit::test]
async fn the_pointer_alone_makes_no_copy_of_the_screen(cx: &mut TestAppContext) {
    let fixture = with_link(cx).await;
    let copy = |cx: &TestAppContext| fixture.view.read_with(cx, |view, _| view.screen.clone());
    let first = copy(cx);
    fixture.hover((6.5, 0.5), cx);
    assert!(fixture.underlined(cx).is_some());
    fixture.hover((40.5, 0.5), cx);
    assert!(fixture.underlined(cx).is_none());
    assert!(Rc::ptr_eq(&first, &copy(cx)));

    // The new text is not on the screen yet, so nothing in it can be pointed at.
    fixture.output("\x1b[Hsee https://evil.example/");
    fixture.hover((6.5, 0.5), cx);
    assert!(fixture.underlined(cx).is_none());
    assert!(Rc::ptr_eq(&first, &copy(cx)));
    fixture.frame(cx);
    assert_eq!(fixture.underlined(cx).unwrap().1, "https://evil.example/");
}
