//! Clicks that open nothing.

use super::*;

#[gpui_kit::test]
async fn nothing_else_opens_a_link(cx: &mut TestAppContext) {
    let fixture = with_link(cx).await;
    let (none, on) = (Modifiers::none(), (6.5, 0.5));
    let more = |shift, alt| Modifiers {
        shift,
        alt,
        ..ctrl()
    };
    let win = Modifiers {
        platform: true,
        ..ctrl()
    };
    // What is held at the press and at the release, and where that is.
    for (name, pressed, released, to) in [
        ("no Ctrl", none, none, on),
        ("Ctrl too late", none, ctrl(), on),
        ("Ctrl too short", ctrl(), none, on),
        ("Shift too late", ctrl(), more(true, false), on),
        ("Shift and AltGr", more(true, true), more(true, true), on),
        ("AltGr", more(false, true), more(false, true), on),
        ("Win", win, win, on),
        ("beside it", ctrl(), ctrl(), (1.5, 0.5)),
        ("another link", ctrl(), ctrl(), (3.5, 1.5)),
        ("outside", ctrl(), ctrl(), (6.5, -1.5)),
    ] {
        // What the last one has selected is on the screen.
        fixture.frame(cx);
        fixture.moved(None, pressed, on, cx);
        assert_eq!(
            fixture.underlined(cx).is_some(),
            pressed == ctrl(),
            "{name}"
        );
        fixture.down_with(pressed, LEFT, on, 1, cx);
        fixture.moved(Some(LEFT), released, to, cx);
        fixture.up_with(released, to, cx);
        assert_eq!(cx.opened_url(), None, "{name}");
    }
    // No event has said that Ctrl has changed.
    for (pressed, released) in [(ctrl(), none), (none, ctrl())] {
        fixture.frame(cx);
        fixture.hover(on, cx);
        assert!(fixture.underlined(cx).is_some());
        fixture.down_with(pressed, LEFT, on, 1, cx);
        fixture.up_with(released, on, cx);
        assert_eq!(cx.opened_url(), None, "{pressed:?}");
    }
    // Something covers the terminal at the release.
    fixture.frame(cx);
    fixture.hover(on, cx);
    fixture.down_with(ctrl(), LEFT, on, 1, cx);
    let release = MouseUpEvent {
        button: LEFT,
        position: fixture.point(on, cx),
        modifiers: ctrl(),
        click_count: 1,
    };
    fixture.update(cx, |view, window, cx| {
        view.update(cx, |view, cx| view.on_mouse_up(&release, false, window, cx));
    });
    assert_eq!(cx.opened_url(), None, "covered");
    // The same address, but another link.
    fixture.hover((3.5, 1.5), cx);
    fixture.down_with(ctrl(), LEFT, (3.5, 1.5), 1, cx);
    fixture.moved(Some(LEFT), ctrl(), (30.5, 1.5), cx);
    fixture.up_with(ctrl(), (30.5, 1.5), cx);
    assert_eq!(cx.opened_url(), None);
    // The second click of a double click.
    fixture.hover(on, cx);
    fixture.down_with(ctrl(), LEFT, on, 2, cx);
    fixture.up_with(ctrl(), on, cx);
    assert_eq!(cx.opened_url(), None);
    // The release went to another window.
    fixture.down_with(ctrl(), LEFT, on, 1, cx);
    fixture.hover(on, cx);
    fixture.up_with(ctrl(), on, cx);
    assert_eq!(cx.opened_url(), None);
}

#[gpui_kit::test]
async fn ctrl_beside_a_link_selects(cx: &mut TestAppContext) {
    let fixture = with_link(cx).await;
    fixture.hover((0.2, 0.5), cx);
    fixture.down_with(ctrl(), LEFT, (0.2, 0.5), 1, cx);
    fixture.moved(Some(LEFT), ctrl(), (8.8, 0.5), cx);
    assert!(fixture.underlined(cx).is_none());
    fixture.up_with(ctrl(), (8.8, 0.5), cx);
    assert_eq!(copied(cx), "see https");
    assert_eq!(cx.opened_url(), None);
}

/// The nearest cell counts for a selection, but not for a link.
#[gpui_kit::test]
async fn beside_the_terminal_there_is_no_link(cx: &mut TestAppContext) {
    let fixture = with_link(cx).await;
    // The pointer has left without an event for it.
    fixture.hover((6.5, 0.5), cx);
    fixture.down_with(ctrl(), LEFT, (6.5, 0.5), 1, cx);
    fixture.up_with(ctrl(), (6.5, -0.1), cx);
    assert_eq!(cx.opened_url(), None);

    // Under the last row there can be less than a row of space.
    let rows = fixture.view.read_with(cx, |view, _| view.size.rows);
    fixture.output(&format!("\x1b[{rows};1H{LINK}"));
    fixture.frame(cx);
    let rows = f32::from(rows);
    fixture.hover((6.5, rows - 0.1), cx);
    assert!(fixture.underlined(cx).is_some());
    fixture.down_with(ctrl(), LEFT, (6.5, rows - 0.1), 1, cx);
    fixture.up_with(ctrl(), (6.5, rows + 0.1), cx);
    assert_eq!(cx.opened_url(), None);
    fixture.click_link((6.5, rows + 0.1), cx);
    assert_eq!(cx.opened_url(), None);
    fixture.hover((6.5, rows + 0.1), cx);
    assert!(fixture.underlined(cx).is_none());
}
