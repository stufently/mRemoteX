//! The list of all tabs.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Anchor, App, Context, FontWeight, Hsla, SharedString, div};

use super::super::MainWindow;
use super::session::dot;
use crate::agents::{Mark, icon::icon};
use crate::session_tab::SessionTab;
use crate::strings;

#[derive(Clone)]
struct Line {
    id: u64,
    title: SharedString,
    /// What the agent or the tab does now.
    state: SharedString,
    color: Hsla,
    mark: Option<Mark>,
    is_here: bool,
}

impl Line {
    fn show(&self, cx: &App) -> impl IntoElement + use<> {
        let sign = match &self.mark {
            Some(mark) => icon(("menu-agent", self.id), mark, cx).into_any_element(),
            None => dot(self.color).into_any_element(),
        };
        let waits = self.mark.as_ref().is_some_and(Mark::surely_waits);
        let state = div().flex_shrink_0().text_xs().child(self.state.clone());
        h_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .child(
                h_flex()
                    .size_4()
                    .flex_shrink_0()
                    .justify_center()
                    .child(sign),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(self.is_here, |this| this.font_weight(FontWeight::SEMIBOLD))
                    .child(self.title.clone()),
            )
            .child(match waits {
                true => state.font_weight(FontWeight::BOLD),
                false => state.text_color(cx.theme().muted_foreground),
            })
    }
}

impl MainWindow {
    /// Also those that do not fit in the bar. The one of the kit has no name for a screen reader.
    pub(super) fn all_tabs_menu(
        &self,
        active: usize,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let main = cx.weak_entity();
        let tabs = self.tabs.iter().enumerate().map(|(index, tab)| {
            let mark = self.agent_mark(tab, cx);
            let words = mark.as_ref().map(|mark| mark.words.clone());
            Line {
                id: tab.id,
                title: tab.title.clone(),
                state: words.unwrap_or_else(|| self.short_state(tab, cx)),
                color: self.state_color(tab, cx),
                mark,
                is_here: index == active,
            }
        });
        let tabs: Vec<_> = tabs.collect();
        Button::new("all-tabs")
            .ghost()
            .xsmall()
            .dropdown_caret(true)
            .tooltip(strings::ALL_TABS)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                let mut menu = menu.scrollable(true);
                for line in tabs.iter().cloned() {
                    let (main, id, is_here) = (main.clone(), line.id, line.is_here);
                    let label = strings::row_with_caption(&line.title, &line.state);
                    let item = PopupMenuItem::element(move |_, cx| line.show(cx))
                        .accessibility_label(label)
                        .checked(is_here);
                    menu = menu.item(item.on_click(move |_, window, cx| {
                        let _ = main.update(cx, |main, cx| {
                            let index = main.tabs.iter().position(|tab| tab.id == id);
                            if let Some(index) = index {
                                main.select_tab(index, window, cx);
                                main.scroll_to_active_tab();
                            }
                        });
                    }));
                }
                menu
            })
    }

    /// Without the reason of an end and without a countdown, which would stand still in a menu.
    fn short_state(&self, tab: &SessionTab, cx: &Context<Self>) -> SharedString {
        match tab.is_over() {
            _ if self.waits_for_answer(tab) => strings::WAITING_FOR_ANSWER.into(),
            _ if tab.comes_back() => strings::TRYING_AGAIN.into(),
            true if tab.is_local() => strings::SHELL_IS_OVER.into(),
            true => strings::NO_CONNECTION.into(),
            false => tab.state_text(cx.background_executor().now()),
        }
    }
}
