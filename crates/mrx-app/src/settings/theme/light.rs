//! The light theme is the one of the kit, but for the tabs.

use std::rc::Rc;

use gpui_kit::component::ThemeConfig;

/// The names of the tabs that are not on the screen are paler, so that the other one stands out.
pub fn with_quiet_tabs(kit: &ThemeConfig) -> Rc<ThemeConfig> {
    let mut theme = kit.clone();
    theme.colors.tab_foreground = Some("#666666".into());
    Rc::new(theme)
}
