//! A box with lines of a text. It does not grow with them: a long list scrolls, with the wheel
//! and with the keyboard, and only what is seen is drawn.

use std::rc::Rc;

use gpui_kit::component::label::Label;
use gpui_kit::component::scroll::{ScrollableElement, Scrollbar};
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, FocusHandle, KeyDownEvent, ListAlignment, ListOffset, ListState, Role, SharedString,
    TestSupportExt as _, div, list, px, rems,
};

use crate::scrollbar;

/// The box is as high as so many rows at most.
pub const MOST_ROWS: usize = 11;
/// About as many letters fit into a row.
const LETTERS: usize = 60;
/// In rem.
pub const ROW: f32 = 1.25;
const STEP: f32 = 24.;
const PAGE: f32 = 200.;

#[derive(Clone, PartialEq, Eq)]
pub struct Line {
    pub text: SharedString,
    /// Belongs to the line above it.
    pub is_item: bool,
    /// What a screen reader says in place of the text, if that alone does not tell what it is.
    pub spoken: Option<SharedString>,
}

pub fn title(text: String) -> Line {
    Line {
        text: text.into(),
        is_item: false,
        spoken: None,
    }
}

pub fn item(text: String) -> Line {
    Line {
        text: text.into(),
        is_item: true,
        spoken: None,
    }
}

/// Like `item`, for a line of a file.
pub fn spoken_item(text: String, spoken: String) -> Line {
    Line {
        spoken: Some(spoken.into()),
        ..item(text)
    }
}

pub struct Lines {
    id: &'static str,
    label: &'static str,
    lines: Rc<[Line]>,
    list: ListState,
    focus: FocusHandle,
}

impl Lines {
    pub fn new(id: &'static str, label: &'static str, cx: &App) -> Self {
        Self {
            id,
            label,
            lines: Rc::new([]),
            // What is above and below is measured, so that a page can go there.
            list: ListState::new(0, ListAlignment::Top, px(2. * PAGE)),
            focus: cx.focus_handle(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// The same lines stay where they are.
    pub fn set(&mut self, lines: Vec<Line>) {
        if *self.lines != *lines {
            self.list.reset(lines.len());
            self.lines = lines.into();
        }
    }

    fn rows(&self) -> usize {
        let lines = self.lines.iter().take(MOST_ROWS + 1);
        lines
            .map(|line| 1 + line.text.chars().count() / LETTERS)
            .sum()
    }

    pub fn render(&self, cx: &App) -> impl IntoElement + use<> {
        self.list_box(MOST_ROWS, cx).vertical_scrollbar(&self.list)
    }

    /// Not higher than so many rows, for a window with little room. The scrollbar is always seen.
    pub fn render_low(&self, most_rows: usize, cx: &App) -> impl IntoElement + use<> {
        scrollbar::always(self.list_box(most_rows, cx), &self.list)
    }

    fn list_box(&self, most_rows: usize, cx: &App) -> impl ScrollableElement + use<> {
        let rows = self.rows().min(most_rows);
        let (lines, state) = (self.lines.clone(), self.list.clone());
        let ring = cx.theme().ring;
        div()
            .id(self.id)
            .test_support()
            .track_focus(&self.focus.clone().tab_stop(true))
            .role(Role::List)
            .aria_label(self.label)
            .on_key_down(move |event, _, cx| {
                if scroll(&state, event) {
                    cx.stop_propagation();
                    cx.refresh_windows();
                }
            })
            .relative()
            .w_full()
            .pl_2()
            // The scrollbar lies over the lines.
            .pr(Scrollbar::width())
            .py(rems(ROW / 2.))
            .border_1()
            .border_color(cx.theme().border)
            .rounded_md()
            .focus(move |style| style.border_color(ring))
            .text_sm()
            .child(
                list(self.list.clone(), move |index, _, _| row(&lines, index))
                    .w_full()
                    .h(rems(ROW * rows as f32)),
            )
    }
}

fn row(lines: &[Line], index: usize) -> gpui_kit::AnyElement {
    let Some(line) = lines.get(index) else {
        return div().into_any_element();
    };
    v_flex()
        .w_full()
        .line_height(rems(ROW))
        .when(line.is_item, |row| row.pl_4())
        .child(match &line.spoken {
            Some(spoken) => div()
                .id(("line", index))
                .test_support()
                .role(Role::Label)
                .aria_value(spoken.clone())
                .child(line.text.clone())
                .into_any_element(),
            None => Label::new(line.text.clone())
                .id(("line", index))
                .into_any_element(),
        })
        .into_any_element()
}

/// `false`: the key means something else.
fn scroll(list: &ListState, event: &KeyDownEvent) -> bool {
    if event.keystroke.modifiers.modified() {
        return false;
    }
    match event.keystroke.key.as_str() {
        "down" => list.scroll_by(px(STEP)),
        "up" => list.scroll_by(px(-STEP)),
        "pagedown" => list.scroll_by(px(PAGE)),
        "pageup" => list.scroll_by(px(-PAGE)),
        "home" => list.scroll_to(ListOffset::default()),
        "end" => list.scroll_to_end(),
        _ => return false,
    }
    true
}
