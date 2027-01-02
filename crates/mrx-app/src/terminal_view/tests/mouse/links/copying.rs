//! Ctrl, Shift and a click copy the address.

use mrx_term::Doubt;

use super::*;
use crate::clipboard::tests::notices;
use crate::terminal_view::LinkClick;

const BOTH: Modifiers = Modifiers {
    control: true,
    shift: true,
    alt: false,
    platform: false,
    function: false,
};

#[gpui_kit::test]
async fn shift_and_ctrl_copy_a_link(cx: &mut TestAppContext) {
    // The program has the mouse, also without a button.
    for program in ["", DRAG, "\x1b[?1003h\x1b[?1006h"] {
        let fixture = with_link(cx).await;
        fixture.output(program);
        fixture.frame(cx);
        fixture.moved(None, BOTH, (6.5, 0.5), cx);
        let click = fixture.view.read_with(cx, |view, _| view.link_click());
        assert_eq!(click, Some(LinkClick::Copy));
        assert_eq!(fixture.underlined(cx).unwrap().1, LINK);
        fixture.down_with(BOTH, LEFT, (6.5, 0.5), 1, cx);
        assert_eq!(copied(cx), OLD, "the button is still held");
        // Shift is let go first.
        fixture.up_with(ctrl(), (6.5, 0.5), cx);
        assert_eq!(copied(cx), LINK, "{program:?}");
        assert_eq!(notices(fixture.window, cx), 1);
        assert_eq!(
            (cx.opened_url(), fixture.remote.take()),
            (None, String::new())
        );

        // Beside a link they select, as Shift alone does.
        fixture.frame(cx);
        fixture.moved(None, BOTH, (0.2, 0.5), cx);
        fixture.down_with(BOTH, LEFT, (0.2, 0.5), 1, cx);
        fixture.moved(Some(LEFT), BOTH, (2.8, 0.5), cx);
        fixture.up_with(BOTH, (2.8, 0.5), cx);
        assert_eq!(copied(cx), "see", "{program:?}");
        assert_eq!(fixture.remote.take(), "");
    }
}

/// A copy does no harm, so there is no question, but the person has to know.
#[gpui_kit::test]
async fn a_doubtful_link_is_copied_at_once(cx: &mut TestAppContext) {
    let marked = "\x1b]8;;https://evil.example/\x07bank.com\x1b]8;;\x07";
    let fixture = showing(marked, cx).await;
    fixture.moved(None, BOTH, (2.5, 0.5), cx);
    fixture.down_with(BOTH, LEFT, (2.5, 0.5), 1, cx);
    fixture.up_with(BOTH, (2.5, 0.5), cx);
    assert_eq!(copied(cx), "https://evil.example/");
    assert!(!fixture.asks(cx));
    fixture.visual(cx).simulate_accessibility_activation();
    let tree = fixture.update(cx, |_, window, cx| {
        window.render_frame(cx);
        window.debug_a11y_tree_json().unwrap()
    });
    let notice = crate::strings::doubtful_link_copied(Doubt::OtherText);
    assert!(tree.contains(notice), "{tree}");
}
