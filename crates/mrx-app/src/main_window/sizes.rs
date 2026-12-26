//! The size of the terminals and the place of the tabs in their bar.

use std::time::Duration;

use gpui_kit::{Context, px};
use mrx_term::GridSize;

use super::MainWindow;

/// How long the size must stay the same before the hidden terminals follow. Each
/// of them has to wrap its whole scrollback again.
pub(super) const RESIZE_DELAY: Duration = Duration::from_millis(150);
/// Lets the window answer between two terminals.
pub(super) const RESIZE_PAUSE: Duration = Duration::from_millis(1);

impl MainWindow {
    /// The bar does this in its next layout.
    pub(super) fn scroll_to_active_tab(&self) {
        if let Some(active) = self.tabs.active() {
            self.tab_scroll.scroll_to_item(active);
        }
    }

    /// Titles from the servers and the size of the window move the tabs. The active
    /// one stays in view, unless the user has scrolled it away.
    pub(super) fn hold_active_tab(&self) {
        let bar = self.tab_scroll.bounds();
        let active = self.tabs.active();
        let tab = active.and_then(|active| self.tab_scroll.bounds_for_item(active));
        let Some(tab) = tab else {
            return;
        };
        let left = tab.left() + self.tab_scroll.offset().x;
        let right = left + tab.size.width;
        if left >= bar.left() - px(0.5) && right <= bar.right() + px(0.5) {
            self.scroll_to_active_tab();
        }
    }

    pub(super) fn grid_changed(&mut self, grid: GridSize, cx: &mut Context<Self>) {
        self.grid = grid;
        self.resizing = Some(cx.spawn(async move |main, cx| {
            cx.background_executor().timer(RESIZE_DELAY).await;
            while let Ok(true) = main.update(cx, |main, cx| main.settle_one_tab(cx)) {
                cx.background_executor().timer(RESIZE_PAUSE).await;
            }
        }));
        cx.notify();
    }

    /// The window has another size and no tabs.
    pub(super) fn future_grid_changed(&mut self, grid: GridSize, cx: &mut Context<Self>) {
        if self.tabs.len() == 0 && self.grid != grid {
            self.grid = grid;
            cx.notify();
        }
    }

    /// Brings one terminal to the size of the visible one. `false` if there is none
    /// left to do.
    pub(super) fn settle_one_tab(&mut self, cx: &mut Context<Self>) -> bool {
        let grid = self.grid;
        self.tabs
            .iter()
            .any(|tab| tab.view.update(cx, |view, _| view.settle(grid)))
    }

    pub(super) fn settle_tabs(&mut self, cx: &mut Context<Self>) {
        while self.settle_one_tab(cx) {}
    }
}
