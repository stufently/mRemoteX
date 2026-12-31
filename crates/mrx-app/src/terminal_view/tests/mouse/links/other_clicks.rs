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
    // What is held at the press and at the release, and where that is.
    for (name, pressed, released, to) in [
        ("no Ctrl", none, none, on),
        ("Ctrl too late", none, ctrl(), on),
        ("Ctrl too short", ctrl(), none, on),
        ("Shift", more(true, false), more(true, false), on),
        ("AltGr", more(false, true), more(false, true), on),
        ("beside it", ctrl(), ctrl(), (1.5, 0.5)),
        ("another link", ctrl(), ctrl(), (3.5, 1.5)),
        ("outside", ctrl(), ctrl(), (6.5, -1.5)),
    ] {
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
