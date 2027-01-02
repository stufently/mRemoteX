//! The keys of the whole window.

use gpui_kit::{App, KeyBinding, actions};

use crate::{search_bar, settings};

actions!(
    mremotex,
    [
        NextTab,
        PreviousTab,
        NextAgent,
        FindInTerminal,
        QuickConnection,
        ToggleSide,
        FullScreen
    ]
);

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
        KeyBinding::new("ctrl-shift-т", QuickConnection, None),
        KeyBinding::new("ctrl-shift-n", QuickConnection, None),
        // Not Ctrl+B, which is the prefix of tmux.
        KeyBinding::new("ctrl-shift-и", ToggleSide, None),
        KeyBinding::new("ctrl-shift-b", ToggleSide, None),
        // Only for the menu, which shows it. Nothing takes the action: `full_screen.rs` has the key.
        KeyBinding::new("f11", FullScreen, None),
    ]);
}
