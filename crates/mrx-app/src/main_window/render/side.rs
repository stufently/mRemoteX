//! The tree and the properties next to the sessions.

use gpui_kit::component::resizable::{h_resizable, resizable_panel, v_resizable};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Pixels, px};

use super::super::MainWindow;
use super::super::stage::Stage;

/// The first width. `main` makes the window wider by it, so that a terminal keeps its columns.
pub const SIDE_WIDTH: Pixels = px(280.);
const MIN_WIDTH: Pixels = px(200.);
const MIN_HEIGHT: Pixels = px(120.);

impl MainWindow {
    /// The user can move both borders.
    pub(super) fn with_side(&self, sessions: impl IntoElement) -> AnyElement {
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
        h_resizable("window")
            .child(
                resizable_panel()
                    .size(SIDE_WIDTH)
                    .size_range(MIN_WIDTH..px(600.))
                    .child(left),
            )
            .child(resizable_panel().child(sessions))
            .into_any_element()
    }
}
