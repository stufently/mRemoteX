//! Page Up and Page Down for all that is over the buttons: a low window does not show all of it.

use gpui_kit::{KeyDownEvent, ScrollHandle, point, px};

/// `false`: the key means something else.
pub(super) fn turn_page(scroll: &ScrollHandle, event: &KeyDownEvent) -> bool {
    let page = scroll.bounds().size.height * 0.9;
    let step = match event.keystroke.key.as_str() {
        _ if event.keystroke.modifiers.modified() => return false,
        "pagedown" => -page,
        "pageup" => page,
        _ => return false,
    };
    let (now, most) = (scroll.offset(), scroll.max_offset().y);
    scroll.set_offset(point(now.x, (now.y + step).clamp(-most, px(0.))));
    true
}
