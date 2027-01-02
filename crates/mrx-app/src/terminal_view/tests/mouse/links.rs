//! Web links and Ctrl.

use gpui_kit::component::WindowExt as _;
use gpui_kit::test::TestWindowExt as _;

use super::*;
use crate::double_click::let_time_pass;

mod changes;
mod copying;
mod other_clicks;

const LINK: &str = "https://example.com/a";
const LEFT: MouseButton = MouseButton::Left;

/// Rows with their first and last column, and an address.
type Shown = (Vec<(u16, u16, u16)>, String);

/// Links and other text: the first link is in the first row from the fifth cell on.
async fn with_link(cx: &mut TestAppContext) -> Fixture {
    let output = format!("see {LINK} now\r\n{LINK} {LINK}");
    showing(&output, cx).await
}

fn ctrl() -> Modifiers {
    Modifiers::control()
}

impl Fixture {
    fn moved(
        &self,
        held: Option<MouseButton>,
        modifiers: Modifiers,
        at: Cells,
        cx: &TestAppContext,
    ) {
        self.visual(cx).simulate_event(MouseMoveEvent {
            position: self.point(at, cx),
            pressed_button: held,
            modifiers,
        });
    }

    fn hover(&self, at: Cells, cx: &TestAppContext) {
        self.moved(None, ctrl(), at, cx);
    }

    fn up_with(&self, modifiers: Modifiers, at: Cells, cx: &TestAppContext) {
        self.visual(cx).simulate_event(MouseUpEvent {
            button: LEFT,
            position: self.point(at, cx),
            modifiers,
            click_count: 1,
        });
    }

    fn click_link(&self, at: Cells, cx: &TestAppContext) {
        self.down_with(ctrl(), LEFT, at, 1, cx);
        self.up_with(ctrl(), at, cx);
    }

    /// The cells that are underlined, and the address for the status bar.
    fn underlined(&self, cx: &mut TestAppContext) -> Option<Shown> {
        self.update(cx, |view, window, cx| {
            let view = view.read(cx);
            let cells = view.overlay(window).link?;
            Some((cells, view.link_address()?.as_str().to_owned()))
        })
    }

    fn asks(&self, cx: &mut TestAppContext) -> bool {
        self.update(cx, |_, window, cx| window.has_active_dialog(cx))
    }

    fn choose(&self, id: &'static str, cx: &mut TestAppContext) {
        let_time_pass();
        self.update(cx, |_, window, cx| {
            window.render_frame(cx);
            window.click(id, cx);
        });
    }
}

#[gpui_kit::test]
async fn ctrl_shows_a_link_and_a_click_opens_it(cx: &mut TestAppContext) {
    let fixture = with_link(cx).await;
    fixture.move_to(None, (6.5, 0.5), cx);
    assert!(fixture.underlined(cx).is_none(), "without Ctrl");
    // The pointer does not move.
    fixture.visual(cx).simulate_modifiers_change(ctrl());
    let shown = (vec![(0, 4, 24)], LINK.to_owned());
    assert_eq!(fixture.underlined(cx), Some(shown));
    fixture
        .visual(cx)
        .simulate_modifiers_change(Modifiers::none());
    assert!(fixture.underlined(cx).is_none());

    fixture.hover((6.5, 0.5), cx);
    fixture.down_with(ctrl(), LEFT, (6.5, 0.5), 1, cx);
    assert_eq!(cx.opened_url(), None, "the button is still held");
    // Another cell of the same link.
    fixture.moved(Some(LEFT), ctrl(), (9.5, 0.5), cx);
    fixture.up_with(ctrl(), (9.5, 0.5), cx);
    assert_eq!(cx.opened_url().as_deref(), Some(LINK));
    assert_eq!(copied(cx), OLD);
    assert_eq!(fixture.highlighted(cx), "");
}

#[gpui_kit::test]
async fn a_program_with_the_mouse_gets_everything_but_links(cx: &mut TestAppContext) {
    let fixture = with_link(cx).await;
    fixture.output(DRAG);
    fixture.frame(cx);
    fixture.hover((6.5, 0.5), cx);
    fixture.click_link((6.5, 0.5), cx);
    assert_eq!(fixture.remote.take(), "");
    assert_eq!(cx.opened_url().as_deref(), Some(LINK));

    fixture.hover((1.5, 0.5), cx);
    fixture.click_link((1.5, 0.5), cx);
    assert_eq!(fixture.remote.take(), "\x1b[<16;2;1M\x1b[<16;2;1m");
    // Without Ctrl a link is like any other text.
    fixture.move_to(None, (6.5, 0.5), cx);
    fixture.down(LEFT, (6.5, 0.5), 1, cx);
    fixture.up(LEFT, (6.5, 0.5), cx);
    assert_eq!(fixture.remote.take(), "\x1b[<0;7;1M\x1b[<0;7;1m");
}

#[gpui_kit::test]
async fn a_doubtful_link_is_opened_after_a_question(cx: &mut TestAppContext) {
    let marked = "\x1b]8;;https://evil.example/\x07bank.com\x1b]8;;\x07";
    let fixture = showing(marked, cx).await;
    for answer in ["ask-cancel", "open-link"] {
        fixture.hover((2.5, 0.5), cx);
        fixture.click_link((2.5, 0.5), cx);
        assert!(fixture.asks(cx));
        assert_eq!(cx.opened_url(), None);
        // The address of the question counts, not a new one.
        fixture.output("\x1b[H\x1b]8;;https://worse.example/\x07bank.com\x1b]8;;\x07");
        fixture.frame(cx);
        fixture.choose(answer, cx);
        assert!(!fixture.asks(cx));
        fixture.output(&format!("\x1b[H{marked}"));
        fixture.frame(cx);
    }
    assert_eq!(cx.opened_url().as_deref(), Some("https://evil.example/"));
}

#[gpui_kit::test]
async fn a_link_is_left_with_the_terminal(cx: &mut TestAppContext) {
    let fixture = with_link(cx).await;
    let leave: [fn(&Fixture, &mut TestAppContext); 5] = [
        |fixture, cx| {
            // The next frame gives it the size of the window again.
            fixture.update(cx, |view, window, cx| {
                let size = mrx_term::GridSize::new(70, 20);
                view.update(cx, |view, _| view.resize(size));
                window.render_frame(cx);
            });
        },
        |fixture, cx| fixture.hover((6.5, 5.5), cx),
        |fixture, cx| fixture.hover((6.5, -1.5), cx),
        |fixture, cx| fixture.visual(cx).deactivate_window(),
        |fixture, cx| {
            fixture.update(cx, |view, _, cx| {
                view.update(cx, |view, cx| view.set_visible(false, cx));
            });
        },
    ];
    for leave in leave {
        fixture.hover((6.5, 0.5), cx);
        assert!(fixture.underlined(cx).is_some());
        leave(&fixture, cx);
        assert!(fixture.underlined(cx).is_none());
    }
}
