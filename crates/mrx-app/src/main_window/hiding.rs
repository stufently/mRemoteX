//! The tree and the properties can go, for a terminal as wide as the window, and the properties
//! alone, for a longer tree.

use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Focusable as _, Window};
use mrx_store::Settings;

use super::MainWindow;
use super::keys::ToggleSide;
use crate::settings;

impl MainWindow {
    pub(super) fn toggle_side(
        &mut self,
        _: &ToggleSide,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // An open question can be about what is there.
        if window.has_active_dialog(cx) {
            return;
        }
        match settings::current(cx).side_hidden {
            true => self.show_side(cx),
            false => self.hide_side(window, cx),
        }
    }

    pub(super) fn show_side(&mut self, cx: &mut Context<Self>) {
        if settings::current(cx).side_hidden {
            settings::change(cx, |settings| settings.side_hidden = false);
        }
    }

    pub(super) fn hide_side(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hide(|settings| settings.side_hidden = true, window, cx);
    }

    /// For whatever sends a person there. A hidden side stays hidden.
    pub(super) fn show_properties(&mut self, cx: &mut Context<Self>) {
        if settings::current(cx).properties_hidden {
            settings::change(cx, |settings| settings.properties_hidden = false);
        }
    }

    pub(super) fn hide_properties(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hide(|settings| settings.properties_hidden = true, window, cx);
    }

    /// Not with a text that the properties refuse: nobody would see why it was not saved.
    fn hide(
        &mut self,
        change: impl FnOnce(&mut Settings),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(properties) = self.stage.properties().cloned() else {
            return;
        };
        if properties.update(cx, |properties, cx| properties.refuses(window, cx)) {
            return;
        }
        settings::change(cx, change);
        // Whatever else has the keyboard goes now, or is a button.
        let search = self.tabs.active_tab().and_then(|tab| tab.search.as_ref());
        let is_typing = self.form.read(cx).is_focused(window, cx)
            || search
                .is_some_and(|search| search.read(cx).text.focus_handle(cx).is_focused(window));
        if !is_typing {
            self.focus_active(window, cx);
        }
        // Last: a question about it takes the keyboard and gives it back to who has it now.
        properties.update(cx, |properties, cx| properties.settle(window, cx));
    }
}
