//! The list of the sessions of a server after a double click on it. It only asks: the tab goes on.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, FocusHandle, SharedString, TestSupportExt as _, Window, div, px, rems};
use mrx_tmux::SessionKey;

use crate::double_click::Typing;
use crate::strings;

pub struct Row {
    pub key: SessionKey,
    /// Safe to show.
    pub name: SharedString,
    pub caption: Option<&'static str>,
}

#[derive(Clone, Copy)]
pub enum Choice {
    Session(SessionKey),
    Shell,
}

type Then = Box<dyn FnOnce(Option<Choice>, &mut Window, &mut App)>;
type Give = Rc<dyn Fn(Option<Choice>, &mut Window, &mut App)>;

/// What each part of the dialog needs to answer once.
#[derive(Clone)]
struct Answer {
    give: Give,
    typing: Rc<Typing>,
}

impl Answer {
    /// Not with what was meant for a terminal: the list comes by itself.
    fn choose(&self, choice: Option<Choice>, window: &mut Window, cx: &mut App) {
        if !self.typing.is_too_fresh() {
            (self.give)(choice, window, cx);
        }
    }

    fn button(&self, id: impl Into<gpui_kit::ElementId>, choice: Option<Choice>) -> Button {
        let answer = self.clone();
        Button::new(id).on_click(move |_, window, cx| answer.choose(choice, window, cx))
    }
}

/// Opens the list. `server` is safe to show. `then` gets `None` if the user wants nothing.
/// Whoever closes the dialog by its id gets no answer.
pub fn open(
    server: &str,
    rows: Vec<Row>,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(Option<Choice>, &mut Window, &mut App) + 'static,
) -> DialogId {
    let then: Cell<Option<Then>> = Cell::new(Some(Box::new(then)));
    let opened: Rc<Cell<Option<DialogId>>> = Rc::default();
    let dialog = opened.clone();
    let give = move |choice, window: &mut Window, cx: &mut App| {
        // Closing the dialog comes here again.
        let then = then.take();
        if let Some(dialog) = dialog.take() {
            window.close_dialog_by_id(dialog, cx);
        }
        if let Some(then) = then {
            then(choice, window, cx);
        }
    };
    let answer = Answer {
        give: Rc::new(give),
        typing: Typing::unexpected(window, cx),
    };
    let title = SharedString::from(strings::sessions_on(server));
    // No button has the keyboard at first.
    let focus = cx.focus_handle();
    let first = focus.clone();
    let id = window.open_dialog(cx, move |this, _, cx| {
        let (cancelled, closed) = (answer.clone(), answer.clone());
        this.width(px(480.))
            .title(title.clone())
            .overlay_closable(false)
            // Enter that no button takes.
            .on_ok(|_, _, _| false)
            .on_cancel(move |_, _, _| !cancelled.typing.is_too_fresh())
            .on_close(move |_, window, cx| (closed.give)(None, window, cx))
            .child(answer.typing.guard(content(&rows, &answer, &focus, cx)))
    });
    opened.set(Some(id));
    first.focus(window, cx);
    id
}

fn content(
    rows: &[Row],
    answer: &Answer,
    focus: &FocusHandle,
    cx: &App,
) -> impl IntoElement + use<> {
    let muted = cx.theme().muted_foreground;
    let rows = rows.iter().enumerate().map(|(index, row)| {
        let label = match row.caption {
            Some(caption) => strings::row_with_caption(&row.name, caption).into(),
            None => row.name.clone(),
        };
        let caption = row.caption.map(|caption| {
            div()
                .flex_shrink_0()
                .text_xs()
                .text_color(muted)
                .child(caption)
        });
        answer
            .button(("session-choice", index), Some(Choice::Session(row.key)))
            .w_full()
            .accessibility_label(label)
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .child(div().flex_1().min_w_0().truncate().child(row.name.clone()))
                    .children(caption),
            )
    });
    v_flex()
        .id("sessions")
        .test_support()
        .track_focus(focus)
        .gap_3()
        .text_sm()
        .child(
            v_flex()
                .max_h(rems(20.))
                .gap_1()
                .overflow_y_scrollbar()
                .children(rows),
        )
        .child(
            h_flex()
                .justify_end()
                .gap_2()
                .child(
                    answer
                        .button("choose-shell", Some(Choice::Shell))
                        .label(strings::OPEN_SHELL),
                )
                .child(answer.button("choose-cancel", None).label(strings::CANCEL)),
        )
}
