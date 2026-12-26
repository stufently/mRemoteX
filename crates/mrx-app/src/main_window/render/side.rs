//! The tree and the properties next to the sessions.

use gpui_kit::component::resizable::{h_resizable, resizable_panel, v_resizable};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Pixels, px};
use mrx_store::Settings;

use super::super::MainWindow;
use super::super::stage::Stage;
use crate::settings;

const MIN_HEIGHT: Pixels = px(120.);

impl MainWindow {
    /// The user can move both borders.
    pub(super) fn with_side(&self, sessions: impl IntoElement, cx: &App) -> AnyElement {
        let Stage::Open { side, .. } = &self.stage else {
            return sessions.into_any_element();
        };
        let left = v_resizable("side")
            .child(
                resizable_panel()
                    .size_range(MIN_HEIGHT..Pixels::MAX)
                    .child(side.tree.clone()),
            )
            .child(
                resizable_panel()
                    .size_range(MIN_HEIGHT..Pixels::MAX)
                    .child(side.properties.clone()),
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
                    .child(left),
            )
            .child(resizable_panel().child(sessions))
            .into_any_element()
    }
}
