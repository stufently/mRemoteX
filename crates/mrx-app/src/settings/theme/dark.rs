//! The colors of the dark theme. Those of the kit are almost black with almost white texts, and next
//! to a terminal that hurts the eyes. What is not here stays as the kit has it.

use std::rc::Rc;

use gpui_kit::SharedString;
use gpui_kit::component::ThemeConfig;
use mrx_term::DEFAULT_BG;

/// The tree, the properties and the line at the bottom.
const PANEL: &str = "#181818";
/// Dialogs, menus and hints, which lie over the rest.
const ABOVE: &str = "#252526";
const TEXT: &str = "#d4d4d4";
const WEAK_TEXT: &str = "#9d9d9d";
const LINE: &str = "#2f2f2f";

/// `MainWindow` draws its ground with the color of a list, so that dialogs can have another one.
pub fn softer(kit: &ThemeConfig) -> Rc<ThemeConfig> {
    let mut theme = kit.clone();
    let colors = &mut theme.colors;
    let terminal = format!(
        "#{:02x}{:02x}{:02x}",
        DEFAULT_BG.0, DEFAULT_BG.1, DEFAULT_BG.2
    );
    // One with the terminal under it.
    colors.tab_active = Some(terminal.into());
    for (color, value) in [
        (&mut colors.list, PANEL),
        // A little darker, so that the tab on the screen stands out.
        (&mut colors.tab_bar, "#141414"),
        (&mut colors.background, ABOVE),
        (&mut colors.popover, ABOVE),
        (&mut colors.foreground, TEXT),
        (&mut colors.popover_foreground, TEXT),
        (&mut colors.accent_foreground, TEXT),
        (&mut colors.secondary_foreground, TEXT),
        // Also of the row with what is on the screen.
        (&mut colors.tab_active_foreground, "#ffffff"),
        // Also on the yellow of a tab that waits.
        (&mut colors.tab_foreground, "#a6a6a6"),
        (&mut colors.muted_foreground, WEAK_TEXT),
        (&mut colors.border, LINE),
        (&mut colors.window_border, LINE),
        (&mut colors.input, "#4a4a4a"),
        // Over a panel and over a dialog.
        (&mut colors.list_hover, "#ffffff0f"),
        (&mut colors.list_active, "#3b82f628"),
        // A chosen item of a menu.
        (&mut colors.accent, "#333333"),
        (&mut colors.muted, "#2d2d2d"),
        (&mut colors.secondary, "#313131"),
        (&mut colors.secondary_hover, "#383838"),
        (&mut colors.secondary_active, "#2b2b2b"),
        (&mut colors.primary, TEXT),
        (&mut colors.primary_hover, "#e0e0e0"),
        (&mut colors.primary_active, "#bdbdbd"),
    ] {
        *color = Some(SharedString::from(value));
    }
    Rc::new(theme)
}
