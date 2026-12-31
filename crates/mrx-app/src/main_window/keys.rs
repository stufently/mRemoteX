//! The keys of the whole window.

use gpui_kit::{App, KeyBinding, actions};

use crate::{search_bar, settings};

actions!(mremotex, [NextTab, PreviousTab, NextAgent, FindInTerminal]);

/// Call it once, after `gpui_kit::init`.
pub fn init(cx: &mut App) {
    settings::init(cx);
    search_bar::init(cx);
    cx.bind_keys([
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, None),
        // The next key, if the system names it by a Russian layout. A menu shows the last one of an
        // action, so this is first.
        KeyBinding::new("ctrl-shift-о", NextAgent, None),
        KeyBinding::new("ctrl-shift-j", NextAgent, None),
        KeyBinding::new("ctrl-shift-а", FindInTerminal, None),
        KeyBinding::new("ctrl-shift-f", FindInTerminal, None),
    ]);
}
