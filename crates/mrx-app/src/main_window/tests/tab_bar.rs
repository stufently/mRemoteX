//! Which tabs can be seen.

use super::*;

#[gpui_kit::test]
async fn the_active_tab_is_in_view(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    cx.update(|cx| cx.set_reduce_motion(true));
    let (_server, port) = silent_server();
    fixture.quick("connect-many", port, cx);
    fixture.frame(cx);
    fixture.frame(cx);
    assert!(fixture.place(9, cx).1, "after connecting");
    // Longer titles come from the servers a little later.
    fixture.set_titles("admin@a-server-with-a-long-name", cx);
    assert!(fixture.place(9, cx).1, "after the login");
    assert!(!fixture.place(0, cx).1, "the tabs do not fit");

    let steps = [
        ("ctrl-tab", 0),
        ("ctrl-shift-tab", 9),
        ("ctrl-shift-tab", 8),
    ];
    for (key, index) in steps {
        fixture.press(key, cx);
        fixture.frame(cx);
        assert!(fixture.place(index, cx).1, "{key}");
        let marked = fixture.window(cx, |window, _| window.find("here-tab").bounds().origin);
        let tab = fixture.main.read_with(cx, |main, _| {
            let tab = main.tab_scroll.bounds_for_item(index).unwrap();
            tab.origin + main.tab_scroll.offset()
        });
        let (right, down) = (marked.x - tab.x, marked.y - tab.y);
        assert!(right.abs() <= px(1.) && down.abs() <= px(1.), "{key}");
    }

    // A tab that sticks out on the left.
    let clipped = (0..8).rev().find(|index| !fixture.place(*index, cx).1);
    let clipped = clipped.unwrap();
    let position = fixture.main.read_with(cx, |main, _| {
        let tab = main.tab_scroll.bounds_for_item(clipped).unwrap();
        let bar = main.tab_scroll.bounds();
        let left = (tab.left() + main.tab_scroll.offset().x).max(bar.left());
        let right = tab.right() + main.tab_scroll.offset().x;
        assert!(right > left + px(4.), "a part of it can be clicked");
        gpui_kit::point(left + px(2.), tab.center().y)
    });
    let mut visual = gpui_kit::VisualTestContext::from_window(fixture.window, cx);
    visual.simulate_click(position, gpui_kit::Modifiers::none());
    for _ in 0..3 {
        fixture.frame(cx);
    }
    let active = fixture.main.read_with(cx, |main, _| main.tabs.active());
    assert_eq!(active, Some(clipped));
    assert!(fixture.place(clipped, cx).1, "after a click");

    // The user looks at the other end of the bar and closes a tab there.
    fixture.update(cx, |main, window, cx| {
        while main.tabs.active() != Some(0) {
            main.next_tab(&NextTab, window, cx);
        }
    });
    fixture.frame(cx);
    fixture.main.read_with(cx, |main, _| {
        let end = -main.tab_scroll.max_offset().x;
        main.tab_scroll.set_offset(gpui_kit::point(end, px(0.)));
    });
    fixture.frame(cx);
    assert!(!fixture.place(0, cx).1);
    fixture.update(cx, |main, window, cx| main.close_tab(9, window, cx));
    fixture.frame(cx);
    assert!(fixture.place(0, cx).1, "after closing a tab");
}

#[gpui_kit::test]
async fn the_tab_bar_stays_where_the_user_scrolls_it(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    // The tabs do not fit with short titles either.
    cx.simulate_window_resize(fixture.window, size(px(700.), px(500.)));
    let (_server, port) = silent_server();
    fixture.quick("connect-many", port, cx);
    fixture.set_titles("admin@a-server-with-a-long-name", cx);
    assert!(fixture.place(9, cx).1);

    let bar = fixture
        .main
        .read_with(cx, |main, _| main.tab_scroll.bounds());
    let mut visual = gpui_kit::VisualTestContext::from_window(fixture.window, cx);
    visual.simulate_event(gpui_kit::ScrollEvent {
        position: bar.center(),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(5000.), px(0.))),
        ..Default::default()
    });
    fixture.frame(cx);
    let (place, seen) = fixture.place(9, cx);
    assert!(!seen, "{place}");

    // The titles of the hosts come back with the tick.
    cx.executor().advance_clock(TICK * 2);
    cx.run_until_parked();
    fixture.set_titles("admin@a-server-with-a-long-name", cx);
    fixture.say_connected(cx);
    fixture.frame(cx);
    assert!(!fixture.place(9, cx).1);
    assert_eq!(fixture.place(0, cx).0, 0., "at the start of the bar");
}
