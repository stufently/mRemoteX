use gpui_kit::TestAppContext;

use super::*;

fn screen(id: u64, x: f32, y: f32, width: f32, height: f32) -> Screen {
    let all = Bounds {
        origin: point(px(x), px(y)),
        size: size(px(width), px(height)),
    };
    let mut free = all;
    free.size.height -= px(40.);
    Screen {
        id: DisplayId::new(id),
        all,
        free,
    }
}

fn place(x: i32, y: i32, width: u32, height: u32) -> WindowPlace {
    WindowPlace {
        x,
        y,
        width,
        height,
        maximized: false,
    }
}

/// The number of the screen and the place there.
fn fitted(place: WindowPlace, screens: &[Screen]) -> Option<(u64, WindowPlace)> {
    let (id, bounds) = fit(place, screens)?;
    Some((id.into(), of(WindowBounds::Windowed(bounds))))
}

#[test]
fn a_window_returns_to_its_screen() {
    let screens = [
        screen(1, 0., 0., 1920., 1080.),
        screen(2, -1280., 0., 1280., 1024.),
    ];
    let left = place(-1200, 100, 900, 700);
    assert_eq!(fitted(left, &screens), Some((2, left)));
    let right = place(700, 100, 990, 800);
    assert_eq!(fitted(right, &screens), Some((1, right)));
    // The left screen is gone.
    assert_eq!(fitted(left, &screens[..1]), None);
}

/// GPUI makes the window higher than the place by its frame, half of it above and half below: of 39
/// at 100 %, of 71 physical points at 200 %.
#[test]
fn the_first_window_is_all_on_the_screen() {
    const TASKBAR: f32 = 48.;
    for (what, (x, y, width, height), expected) in [
        (
            "3024 × 1662 at 200 %",
            (0., 0., 1512., 831.),
            place(119, 20, 1274, 743),
        ),
        (
            "1920 × 1080 at 150 %",
            (0., 0., 1280., 720.),
            place(3, 20, 1274, 632),
        ),
        (
            "1366 × 768 at 100 %",
            (0., 0., 1366., 768.),
            place(46, 20, 1274, 680),
        ),
        (
            "1920 × 1080 at 100 %",
            (0., 0., 1920., 1080.),
            place(323, 116, 1274, 800),
        ),
        // To the left of the first screen and above it.
        (
            "the second one",
            (-1280., -720., 1280., 720.),
            place(-1277, -700, 1274, 632),
        ),
        (
            "a low and narrow one",
            (-800., 0., 800., 600.),
            place(-800, 20, 800, 512),
        ),
    ] {
        let mut screen = screen(2, x, y, width, height);
        screen.free.size.height = px(height - TASKBAR);
        let bounds = in_the_middle(&screen);
        assert_eq!(of(WindowBounds::Windowed(bounds)), expected, "{what}");
        let free = screen.free;
        assert!(bounds.top() - px(19.5) >= free.top(), "{what}");
        assert!(bounds.bottom() + px(19.5) <= free.bottom(), "{what}");
    }
}

#[gpui_kit::test]
fn window_outside_all_screens_is_centered(cx: &mut TestAppContext) {
    // The test system has one screen of 1920 × 1080.
    cx.update(|cx| {
        let middle = WindowBounds::centered(None, FIRST_SIZE, cx);
        let outside = place(3000, 100, 900, 700);
        for place in [None, Some(outside)] {
            let (screen, bounds) = first(place, cx);
            assert_eq!((screen.is_some(), bounds), (true, middle));
        }
        for maximized in [false, true] {
            let place = WindowPlace {
                maximized,
                ..place(100, 100, 900, 700)
            };
            let (screen, bounds) = first(Some(place), cx);
            assert!(screen.is_some());
            assert_eq!(of(bounds), place);
        }
    });
}

#[test]
fn a_window_stays_within_reach() {
    let screens = [screen(1, 0., 0., 1920., 1080.)];
    for (was, expected) in [
        // Above the screen, over its right edge, and under the taskbar.
        (place(100, -50, 900, 700), place(100, 20, 900, 700)),
        (place(1300, 100, 900, 700), place(1020, 100, 900, 700)),
        (place(100, 600, 900, 700), place(100, 328, 900, 700)),
        // Its frame touches the taskbar: it stays there at each start.
        (place(100, 327, 900, 700), place(100, 327, 900, 700)),
        // From a larger screen, and a useless size.
        (place(0, 20, 3000, 1500), place(0, 20, 1920, 1008)),
        (place(500, 500, 0, 0), place(500, 500, 640, 400)),
    ] {
        assert_eq!(fitted(was, &screens), Some((1, expected)), "{was:?}");
    }
    for nowhere in [
        place(i32::MAX, i32::MAX, u32::MAX, u32::MAX),
        place(i32::MIN, 0, 900, 700),
        place(0, 0, u32::MAX, 1),
    ] {
        assert_eq!(fitted(nowhere, &screens), None, "{nowhere:?}");
    }
}
