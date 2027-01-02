//! The tree and the properties next to the sessions.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::resizable::{h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, Entity, Pixels, Render, StyleRefinement, Window, div, px,
};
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

    /// In the place of the hidden properties, under the tree.
    fn show_properties_button(&self, cx: &Context<Self>) -> Div {
        let button = Button::new("show-properties")
            .ghost()
            .xsmall()
            .w_full()
            .accessibility_label(strings::SHOW_PROPERTIES)
            .tooltip(strings::SHOW_PROPERTIES)
            .child(
                h_flex()
                    .w_full()
                    .gap_1()
                    .child(Icon::new(IconName::PanelBottomOpen).xsmall())
                    .child(strings::PROPERTIES),
            )
            .on_click(cx.listener(|main, _, _, cx| main.show_properties(cx)));
        div()
            .flex_none()
            .p_1()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(button)
    }

    /// The user can move both borders.
    pub(super) fn with_side(
        &self,
        sessions: impl IntoElement,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let Stage::Open { side, .. } = &self.stage else {
            return sessions.into_any_element();
        };
        if settings::current(cx).side_hidden {
            return sessions.into_any_element();
        }
        let is_short = settings::current(cx).properties_hidden;
        let tree = v_flex()
            .size_full()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(if_changed(&side.tree, window)),
            )
            .children(is_short.then(|| self.show_properties_button(cx)));
        let left = v_resizable("side")
            .with_state(&side.heights)
            .child(
                resizable_panel()
                    .size_range(MIN_HEIGHT..Pixels::MAX)
                    .child(tree),
            )
            .child(
                resizable_panel()
                    .visible(!is_short)
                    // Until somebody moves the border, also if they were hidden at the start.
                    .size(window.viewport_size().height / 2.)
                    .size_range(MIN_HEIGHT..Pixels::MAX)
                    .child(if_changed(&side.properties, window)),
            );
        let widths = Settings::TREE_WIDTH;
        let [min, max] = [widths.start(), widths.end()].map(|width| px((*width).into()));
        // It takes the width only once, and a slow disk answers after the first frame.
        h_resizable(("window", settings::reads(cx)))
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
