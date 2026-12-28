//! A question before something that a click cannot take back.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogFooter, DialogId};
use gpui_kit::component::label::Label;
use gpui_kit::component::{WindowExt as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, SharedString, Window, px};

use crate::double_click::Typing;
use crate::strings;

/// The texts are safe to show.
pub struct Question {
    pub title: SharedString,
    pub text: Vec<SharedString>,
    /// What it is about, one on each line.
    pub names: Vec<String>,
    /// The id and the label of the button that says "yes".
    pub agree: (&'static str, &'static str),
}

type Answer = Box<dyn FnOnce(bool, &mut Window, &mut App)>;

/// Opens the question. `answer` gets `true` only from the button that says so. The dialog gives
/// the focus to its first control, which changes nothing, as do Enter and Escape. Whoever closes
/// it by its id gets no answer.
pub fn ask(
    question: Question,
    window: &mut Window,
    cx: &mut App,
    answer: impl FnOnce(bool, &mut Window, &mut App) + 'static,
) -> DialogId {
    let answer: Rc<Cell<Option<Answer>>> = Rc::new(Cell::new(Some(Box::new(answer))));
    let dialog: Rc<Cell<Option<DialogId>>> = Rc::default();
    let opened = dialog.clone();
    let give = Rc::new(move |agreed, window: &mut Window, cx: &mut App| {
        // Closing the dialog comes here again.
        let answer = answer.take();
        if let Some(dialog) = dialog.take() {
            window.close_dialog_by_id(dialog, cx);
        }
        if let Some(answer) = answer {
            answer(agreed, window, cx);
        }
    });
    let typing = Typing::watch(cx);
    let id = window.open_alert_dialog(cx, move |alert, _, _| {
        let (closed, refused, agreed) = (give.clone(), give.clone(), give.clone());
        let text = question.text.iter().enumerate();
        let names = question.names.iter().enumerate();
        let (agree, label) = question.agree;
        let typing = typing.clone();
        alert
            .width(px(480.))
            .title(question.title.clone())
            .child(
                v_flex()
                    .gap_2()
                    .text_sm()
                    .children(
                        text.map(|(index, text)| Label::new(text.clone()).id(("ask-text", index))),
                    )
                    .children((!question.names.is_empty()).then(|| {
                        v_flex().pl_4().children(
                            names.map(|(index, name)| Label::new(name).id(("ask-name", index))),
                        )
                    })),
            )
            .on_close(move |_, window, cx| closed(false, window, cx))
            .footer(
                DialogFooter::new()
                    .child(
                        Button::new("ask-cancel")
                            .primary()
                            .label(strings::CANCEL)
                            .on_click(move |_, window, cx| refused(false, window, cx)),
                    )
                    .child(
                        Button::new(agree)
                            .label(label)
                            .on_click(move |_, window, cx| {
                                if !typing.is_too_fresh() {
                                    agreed(true, window, cx);
                                }
                            }),
                    ),
            )
    });
    opened.set(Some(id));
    id
}
