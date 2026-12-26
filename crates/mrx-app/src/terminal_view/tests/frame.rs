//! The size of the grid and the drawn copy.

use std::cell::RefCell;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{Entity, TestAppContext, px, size};

use mrx_ssh::PtySize;

use super::*;

#[gpui_kit::test]
async fn new_size_is_sent_only_when_the_grid_changes(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let resize = |width: f32, height: f32, cx: &mut TestAppContext| {
        cx.simulate_window_resize(fixture.window, size(px(width), px(height)));
        fixture.update(cx, |_, window, cx| window.render_frame(cx));
        fixture.remote.sizes.take()
    };
    let cell = fixture.view.read_with(cx, |view, _| view.cell);
    let (width, height) = (f32::from(cell.width), f32::from(cell.height));
    resize(width * 100.5, height * 30.5, cx);
    assert_eq!(resize(width * 100.9, height * 30.1, cx), []);
    let expected = PtySize { cols: 90, rows: 30 };
    assert_eq!(resize(width * 90.5, height * 30.5, cx), [expected]);
    assert_eq!(fixture.shared.model.lock().size(), GridSize::new(90, 30));
    let expected = PtySize { cols: 2, rows: 1 };
    assert_eq!(resize(1., 1., cx), [expected]);
}

#[gpui_kit::test]
async fn a_settled_terminal_keeps_no_unused_memory(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let mut settle = |size| fixture.view.update(cx, |view, _| view.settle(size));
    let wider = GridSize::new(131, 41);
    assert!(settle(wider));
    assert_eq!(fixture.shared.model.lock().size(), wider);
    assert!(!fixture.shared.model.lock().free_unused(), "free already");
    assert!(!settle(wider), "nothing to do");
}

#[gpui_kit::test]
async fn a_font_without_a_size_keeps_the_grid(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let area = size(px(800.), px(600.));
    let good = size(px(8.), px(20.));
    let fit = |cell, cx: &mut TestAppContext| {
        let update = |view: &Entity<TerminalView>, _: &mut Window, cx: &mut App| {
            view.update(cx, |view, cx| view.fit(area, cell, cx))
        };
        let drawn = fixture.update(cx, update);
        (drawn, fixture.shared.model.lock().size())
    };
    let grid = GridSize::new(100, 30);
    assert_eq!(fit(good, cx), (good, grid));
    fixture.remote.sizes.take();
    for bad in [
        size(px(0.), px(20.)),
        size(px(8.), px(0.)),
        size(px(-8.), px(20.)),
        size(px(f32::NAN), px(20.)),
        size(px(8.), px(f32::INFINITY)),
    ] {
        assert_eq!(fit(bad, cx), (good, grid), "{bad:?}");
    }
    assert_eq!(fixture.remote.sizes.take(), []);
}

#[gpui_kit::test]
async fn only_new_output_redraws_a_visible_terminal(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let redraws = Rc::new(RefCell::new(0));
    let counter = redraws.clone();
    let observer = |cx: &mut App| cx.observe(&fixture.view, move |_, _| *counter.borrow_mut() += 1);
    let _subscription = cx.update(observer);

    fixture.output("first");
    assert_eq!(fixture.frame(cx), "first");
    assert_eq!(redraws.take(), 1);
    for _ in 0..3 {
        fixture.frame(cx);
    }
    assert_eq!(redraws.take(), 0);

    let set_visible = |visible, cx: &mut TestAppContext| {
        fixture.update(cx, |view, window, cx| {
            view.update(cx, |view, cx| view.set_visible(visible, cx));
            window.render_frame(cx);
        });
    };
    set_visible(false, cx);
    fixture.output(" second");
    assert_eq!(fixture.frame(cx), "first");
    set_visible(true, cx);
    assert_eq!(fixture.frame(cx), "first second");
    fixture.output(" third");
    assert_eq!(fixture.frame(cx), "first second third");
}
