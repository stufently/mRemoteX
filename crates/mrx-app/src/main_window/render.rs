//! How the window looks.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, Hsla, Rems, SharedString, Window, canvas, div, px, rems};

use super::MainWindow;
use super::known_keys::KnownKeys;
use crate::session_tab::{SessionTab, TabState};
use crate::{strings, terminal_view};

/// The height of a `TabBar` of the usual size and look.
const TAB_BAR_HEIGHT: Rems = rems(2.);

impl Render for MainWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.hold_active_tab();
        let has_tabs = self.tabs.active().is_some();
        let theme = cx.theme();
        let (background, foreground) = (theme.background, theme.foreground);
        v_flex()
            .size_full()
            .bg(background)
            .text_color(foreground)
            .on_action(cx.listener(Self::next_tab))
            .on_action(cx.listener(Self::previous_tab))
            .child(
                v_flex()
                    .p_2()
                    .gap_2()
                    .child(self.form.clone())
                    .child(self.load_test_row(cx))
                    .when(has_tabs, |this| this.children(self.problems(cx))),
            )
            .children(self.tabs.active().map(|active| self.tab_bar(active, cx)))
            .child(match self.tabs.active_tab() {
                Some(tab) => session(tab, cx),
                None => self.start(cx).into_any_element(),
            })
            .child(self.status_bar(cx))
    }
}

impl MainWindow {
    fn load_test_row(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (can_fill, can_flood) = (self.can_fill(), self.can_flood());
        let main = cx.weak_entity();
        h_flex()
            .gap_2()
            .child(
                Button::new("load-test")
                    .small()
                    .label(strings::LOAD_TEST)
                    .dropdown_caret(true)
                    .dropdown_menu(move |menu, _, _| {
                        let (fill, flood) = (main.clone(), main.clone());
                        menu.item(
                            PopupMenuItem::new(strings::FILL_SCROLLBACK)
                                .disabled(!can_fill)
                                .on_click(move |_, _, cx| {
                                    let _ = fill.update(cx, |main, _| main.fill_scrollback());
                                }),
                        )
                        .item(
                            PopupMenuItem::new(strings::FLOOD)
                                .disabled(!can_flood)
                                .on_click(move |_, _, cx| {
                                    let _ = flood.update(cx, |main, cx| main.start_flood(cx));
                                }),
                        )
                    }),
            )
            .child(
                Button::new("copy-report")
                    .small()
                    .label(strings::COPY_REPORT)
                    .on_click(cx.listener(|main, _, window, cx| main.copy_report(window, cx))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(strings::LOAD_TEST_WARNING),
            )
    }

    /// The window without tabs. The terminal area is there already, only invisible: the
    /// first session needs its size. The messages lie above it, so that they do not
    /// change this size when they go.
    fn start(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let main = cx.entity();
        let area = canvas(
            move |bounds, window, cx| {
                if let Some(grid) = terminal_view::future_grid(bounds.size, window) {
                    cx.defer(move |cx| {
                        main.update(cx, |main, cx| main.future_grid_changed(grid, cx));
                    });
                }
            },
            |_, _, _, _| {},
        );
        let hint = div()
            .flex_1()
            .p_4()
            .flex()
            .items_center()
            .justify_center()
            .text_color(cx.theme().muted_foreground)
            .child(div().max_w_full().text_center().child(self.hint()));
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                v_flex()
                    .size_full()
                    .invisible()
                    .child(div().flex_shrink_0().h(TAB_BAR_HEIGHT))
                    .child(state_line(cx.theme().foreground).child(strings::CONNECTING))
                    .child(div().flex_1().min_h_0().child(area.size_full())),
            )
            .child(
                v_flex()
                    .absolute()
                    .inset_0()
                    .child(v_flex().px_2().gap_2().children(self.problems(cx)))
                    .child(hint),
            )
    }

    /// What to do first, or why it is not possible yet.
    pub(super) fn hint(&self) -> SharedString {
        match self.keys {
            KnownKeys::Loading => strings::loading_known_hosts(&self.known_hosts).into(),
            _ => strings::START_HINT.into(),
        }
    }

    /// Everything that keeps the program from doing what the user wants.
    fn problems(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let danger = cx.theme().danger;
        let unusable = match &self.keys {
            KnownKeys::Unusable(reason) => Some(reason),
            KnownKeys::Loading | KnownKeys::Ready(_) => None,
        };
        let texts = [unusable, self.problem.as_ref()];
        texts
            .into_iter()
            .flatten()
            .map(|text| message(text.clone(), danger).into_any_element())
            .collect()
    }

    fn tab_bar(&self, active: usize, cx: &Context<Self>) -> impl IntoElement + use<> {
        let tabs = self.tabs.iter().enumerate().map(|(index, tab)| {
            Tab::new()
                .label(tab.title.clone())
                .prefix(div().pl_2().child(dot(state_color(tab, cx))))
                .suffix(
                    div().pr_1().child(
                        Button::new(("close-tab", tab.id))
                            .ghost()
                            .xsmall()
                            .icon(IconName::Close)
                            .tooltip(strings::CLOSE_TAB)
                            .on_click(cx.listener(move |main, _, window, cx| {
                                cx.stop_propagation();
                                main.close_tab(index, window, cx);
                            })),
                    ),
                )
        });
        TabBar::new("tabs")
            .selected_index(active)
            .max_width(px(220.))
            .menu(true)
            .track_scroll(&self.tab_scroll)
            .children(tabs)
            .on_click(cx.listener(|main, index: &usize, window, cx| {
                main.select_tab(*index, window, cx);
            }))
    }

    fn status_bar(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let memory = match &self.memory {
            Ok(memory) => strings::memory(memory.private_bytes, memory.working_set),
            Err(error) => strings::memory_unknown(error),
        };
        let flood = self.flood.as_ref().map(|flood| {
            let flood = flood.report();
            let measured = flood.memory_after.is_some();
            strings::flood_status(flood.running, flood.seconds, flood.bytes, measured)
        });
        h_flex()
            .flex_shrink_0()
            .gap_4()
            .px_2()
            .py_1()
            .border_t_1()
            .border_color(cx.theme().border)
            .text_xs()
            .child(memory)
            .child(strings::tabs_and_grid(self.tabs.len(), self.grid))
            .children(flood)
            .children((!self.keys_in_order).then_some(strings::KEY_ORDER_OFF))
    }
}

/// The terminal under a line that says how the session is doing.
fn session(tab: &SessionTab, cx: &Context<MainWindow>) -> AnyElement {
    let state: SharedString = match &tab.state {
        TabState::Connecting => strings::CONNECTING.into(),
        TabState::Connected => strings::CONNECTED.into(),
        TabState::Ended(reason) => reason.clone(),
    };
    let color = state_color(tab, cx);
    let line = state_line(color)
        .child(
            div()
                .flex_shrink_0()
                .max_w(px(400.))
                .truncate()
                .child(strings::address(&tab.host)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .when(tab.is_over(), |this| this.text_color(color))
                .child(state),
        );
    v_flex()
        .flex_1()
        .min_h_0()
        .child(line)
        .child(div().flex_1().min_h_0().child(tab.view.clone()))
        .into_any_element()
}

/// The line over a terminal, still without its texts.
fn state_line(color: Hsla) -> Div {
    h_flex()
        .flex_shrink_0()
        .gap_2()
        .px_2()
        .py_1()
        .text_sm()
        .child(dot(color))
}

fn state_color(tab: &SessionTab, cx: &Context<MainWindow>) -> Hsla {
    let theme = cx.theme();
    match tab.state {
        TabState::Connecting => theme.warning,
        TabState::Connected => theme.success,
        TabState::Ended(_) => theme.danger,
    }
}

fn dot(color: Hsla) -> impl IntoElement {
    div().flex_shrink_0().size_2().rounded_full().bg(color)
}

fn message(text: SharedString, color: Hsla) -> impl IntoElement {
    div()
        .w_full()
        .p_2()
        .border_1()
        .border_color(color)
        .rounded_md()
        .text_sm()
        .text_color(color)
        .child(text)
}
