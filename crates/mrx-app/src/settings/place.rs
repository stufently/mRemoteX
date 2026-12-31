//! Where the window opens: where it was the last time, if there still is a screen.

use gpui_kit::{App, Bounds, DisplayId, Pixels, Size, WindowBounds, point, px, size};
use mrx_store::WindowPlace;

/// The memory limit is defined for 120 columns: about this width, and the tree.
const FIRST_SIZE: Size<Pixels> = size(px(1274.), px(800.));
pub const MIN_SIZE: Size<Pixels> = size(px(640.), px(400.));
/// The place of a window is the one of its content. Above that is the title, which must stay
/// within reach.
const TITLE: Pixels = px(20.);
/// All of it, up to 31 on Windows. A window without a place of its own shows it whole.
const WHOLE_TITLE: Pixels = px(32.);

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
        None => {
            let first = cx.primary_display().map(|display| display.id());
            let screen = screens.iter().find(|screen| Some(screen.id) == first);
            match screen.or(screens.first()) {
                Some(screen) => (
                    Some(screen.id),
                    WindowBounds::Windowed(in_the_middle(screen)),
                ),
                None => (None, WindowBounds::centered(None, FIRST_SIZE, cx)),
            }
        }
    }
}

fn in_the_middle(screen: &Screen) -> Bounds<Pixels> {
    let free = screen.free;
    within(
        Bounds::centered_at(free.center(), FIRST_SIZE),
        free,
        WHOLE_TITLE,
    )
}

/// None: the middle of the window is on no screen. Otherwise the whole window is on that one.
fn fit(place: WindowPlace, screens: &[Screen]) -> Option<(DisplayId, Bounds<Pixels>)> {
    let was = Bounds {
        origin: point(px(place.x as f32), px(place.y as f32)),
        size: size(px(place.width as f32), px(place.height as f32)),
    };
    let middle = was.center();
    let screen = screens.iter().find(|screen| screen.all.contains(&middle))?;
    Some((screen.id, within(was, screen.free, TITLE)))
}

/// The place moved, and made smaller if it has to be, so that `free` has it and its title.
fn within(place: Bounds<Pixels>, free: Bounds<Pixels>, title: Pixels) -> Bounds<Pixels> {
    let room = size(free.size.width, free.size.height - title);
    let size = place.size.max(&MIN_SIZE).min(&room);
    let (left, top) = (free.left(), free.top() + title);
    let origin = point(
        place.left().min(free.right() - size.width).max(left),
        place.top().min(free.bottom() - size.height).max(top),
    );
    Bounds { origin, size }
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
mod tests;
