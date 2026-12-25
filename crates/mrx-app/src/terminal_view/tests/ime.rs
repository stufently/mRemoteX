use gpui_kit::test::{TestInput, TestWindowExt};
use gpui_kit::{Bounds, ElementInputHandler, TestAppContext, px, size};

use super::Fixture;

#[gpui_kit::test]
async fn typed_text_is_sent_once(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.update(cx, |_, window, cx| window.input("hi, Привет 1", cx));
    assert_eq!(fixture.remote.take(), "hi, Привет 1");
}

#[gpui_kit::test]
async fn composed_text_is_sent_only_when_ready(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.output("\x1b[3;5H");
    fixture.frame(cx);
    fixture.update(cx, |view, window, cx| {
        let bounds = Bounds::new(Default::default(), size(px(800.), px(600.)));
        let mut input = TestInput::new(ElementInputHandler::new(bounds, view.clone()), window);
        input.compose_text(None, "に", None, cx);
        input.compose_text(None, "にほん", None, cx);
        assert_eq!(input.marked_text_range(cx), Some(0..3));
        assert_eq!(view.read(cx).preedit, "にほん");
        assert_eq!(view.read(cx).input_cell(), (4, 2));
        assert_eq!(fixture.remote.take(), "");

        input.commit_text("日本", cx);
        assert_eq!(input.marked_text_range(cx), None);
        assert_eq!(fixture.remote.take(), "日本");

        // Windows ends a cancelled composition with an empty text.
        input.compose_text(None, "に", None, cx);
        input.commit_text("", cx);
        assert_eq!(input.marked_text_range(cx), None);
        assert_eq!(fixture.remote.take(), "");
    });
}

#[gpui_kit::test]
async fn preedit_goes_with_the_focus(cx: &mut TestAppContext) {
    for other_program in [false, true] {
        let fixture = Fixture::new(cx).await;
        fixture.update(cx, |view, window, cx| {
            let bounds = Bounds::new(Default::default(), size(px(800.), px(600.)));
            let handler = ElementInputHandler::new(bounds, view.clone());
            TestInput::new(handler, window).compose_text(None, "に", None, cx);
            assert_eq!(view.read(cx).preedit, "に");
        });
        if other_program {
            fixture.visual(cx).deactivate_window();
        } else {
            fixture.update(cx, |_, window, cx| window.blur(cx));
        }
        assert_eq!(
            fixture.view.read_with(cx, |view, _| view.preedit.clone()),
            ""
        );
        assert_eq!(fixture.remote.take(), "", "it was not ready");
    }
}
