//! Where the window opens: where it was the last time, if there still is a screen.

use gpui_kit::{App, Bounds, DisplayId, Pixels, Size, WindowBounds, point, px, size};
use mrx_store::WindowPlace;

/// The memory limit is defined for 120 columns: about this width, and the tree.
const FIRST_SIZE: Size<Pixels> = size(px(1274.), px(800.));
pub const MIN_SIZE: Size<Pixels> = size(px(640.), px(400.));
/// The place of a window is the one of its content. Above that is the title, which must stay
/// within reach.
const TITLE: Pixels = px(20.);

struct Screen {
    id: DisplayId,
    all: Bounds<Pixels>,
    /// Without the taskbar.
    free: Bounds<Pixels>,
}

/// The screen and the place on it. GPUI looks only at the screen that it is told.
pub fn first(place: Option<WindowPlace>, cx: &App) -> (Option<DisplayId>, WindowBounds) {
    let screens = cx.displays().into_iter().map(|display| Screen {
        id: display.id(),
        all: display.bounds(),
        free: display.visible_bounds(),
    });
    let screens: Vec<_> = screens.collect();
    match place.and_then(|place| Some((place, fit(place, &screens)?))) {
        Some((place, (screen, bounds))) if place.maximized => {
            (Some(screen), WindowBounds::Maximized(bounds))
        }
        Some((_, (screen, bounds))) => (Some(screen), WindowBounds::Windowed(bounds)),
        None => (None, WindowBounds::centered(None, FIRST_SIZE, cx)),
    }
}

/// None: the middle of the window is on no screen. Otherwise the whole window is on that one.
fn fit(place: WindowPlace, screens: &[Screen]) -> Option<(DisplayId, Bounds<Pixels>)> {
    let was = Bounds {
        origin: point(px(place.x as f32), px(place.y as f32)),
        size: size(px(place.width as f32), px(place.height as f32)),
    };
    let middle = was.center();
    let screen = screens.iter().find(|screen| screen.all.contains(&middle))?;
    let free = screen.free;
    let room = size(free.size.width, free.size.height - TITLE);
    let size = was.size.max(&MIN_SIZE).min(&room);
    let (left, top) = (free.left(), free.top() + TITLE);
    let origin = point(
        was.left().min(free.right() - size.width).max(left),
        was.top().min(free.bottom() - size.height).max(top),
    );
    Some((screen.id, Bounds { origin, size }))
}

/// For the settings. A maximized window has the place that it returns to.
pub fn of(bounds: WindowBounds) -> WindowPlace {
    let maximized = matches!(bounds, WindowBounds::Maximized(_));
    let Bounds { origin, size } = bounds.get_bounds();
    // A conversion from a float stops at the limits, and NaN is 0.
    WindowPlace {
        x: origin.x.as_f32().round() as i32,
        y: origin.y.as_f32().round() as i32,
        width: size.width.as_f32().round() as u32,
        height: size.height.as_f32().round() as u32,
        maximized,
    }
}

#[cfg(test)]
mod tests {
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

    #[gpui_kit::test]
    fn window_outside_all_screens_is_centered(cx: &mut TestAppContext) {
        // The test system has one screen of 1920 × 1080.
        cx.update(|cx| {
            let middle = WindowBounds::centered(None, FIRST_SIZE, cx);
            let outside = place(3000, 100, 900, 700);
            for place in [None, Some(outside)] {
                assert_eq!(first(place, cx), (None, middle));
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
            (place(100, 600, 900, 700), place(100, 340, 900, 700)),
            // From a larger screen, and a useless size.
            (place(0, 20, 3000, 1500), place(0, 20, 1920, 1020)),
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
}
