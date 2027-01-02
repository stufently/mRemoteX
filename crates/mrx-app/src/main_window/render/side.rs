//! The tree and the properties next to the sessions.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::resizable::{h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::{IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, Pixels, Render, StyleRefinement, Window, px};
use mrx_store::Settings;

use super::super::MainWindow;
use super::super::stage::Stage;
use crate::{settings, strings};

const MIN_HEIGHT: Pixels = px(120.);

impl MainWindow {
    /// In the place of a hidden side. None: it is there.
    pub(super) fn show_side_button(&self, cx: &Context<Self>) -> Option<Button> {
        settings::current(cx).side_hidden.then(|| {
            Button::new("show-side")
                .ghost()
                .small()
                .icon(IconName::PanelLeftOpen)
                .tooltip(strings::SHOW_SIDE_HINT)
                .accessibility_label(strings::SHOW_SIDE_HINT)
                .on_click(cx.listener(|main, _, _, cx| main.show_side(cx)))
        })
    }

    /// The user can move both borders.
    pub(super) fn with_side(
        &self,
        sessions: impl IntoElement,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let Stage::Open { side, .. } = &self.stage else {
            return sessions.into_any_element();
        };
        if settings::current(cx).side_hidden {
            return sessions.into_any_element();
        }
        let left = v_resizable("side")
            .child(
                resizable_panel()
                    .size_range(MIN_HEIGHT..Pixels::MAX)
                    .child(if_changed(&side.tree, window)),
            )
            .child(
                resizable_panel()
                    .size_range(MIN_HEIGHT..Pixels::MAX)
                    .child(if_changed(&side.properties, window)),
            );
        let widths = Settings::TREE_WIDTH;
        let [min, max] = [widths.start(), widths.end()].map(|width| px((*width).into()));
        h_resizable("window")
            // At the end of a drag. A width that comes from a new size of the window is not saved.
            .on_resize(|panels, _, cx| {
                if let Some(width) = panels.read(cx).sizes().first() {
                    settings::set_tree_width(width.as_f32().round() as u16, cx);
                }
            })
            .child(
                resizable_panel()
                    .size(px(settings::tree_width(cx).into()))
                    .size_range(min..max)
                    // In a larger window the terminal gets the room, and its new size at once.
                    .fixed()
                    .child(left),
            )
            .child(resizable_panel().child(sessions))
            .into_any_element()
    }
}

/// Draws the view anew only after its `cx.notify`, and not with each frame of the terminal. So the
/// view has to notify after each change of what it reads. What is not drawn anew is missing in the
/// tree for a screen reader: with one, everything is.
fn if_changed(view: &Entity<impl Render>, window: &Window) -> AnyElement {
    match window.is_a11y_active() {
        true => view.clone().into_any_element(),
        false => {
            let style = StyleRefinement::default().size_full();
            view.clone().cached(style).into_any_element()
        }
    }
}
