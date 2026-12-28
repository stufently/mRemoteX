//! A question of one login: a password, a passphrase, or what the server wants to know.

mod ended;
mod view;

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, FocusHandle, SharedString, Subscription, Window, px};
use secrecy::SecretString;

use crate::double_click::Typing;

/// What the dialog shows. The texts are safe to show.
pub struct Form {
    pub title: String,
    pub lines: Vec<String>,
    /// Why it asks again.
    pub problem: Option<&'static str>,
    pub fields: Vec<Field>,
    /// A server can have a question without an answer.
    pub may_be_empty: bool,
    /// None: nobody may save the answer.
    pub offer: Option<Offer>,
    /// Nobody has just connected: the user can be typing for the terminal.
    pub is_unexpected: bool,
}

pub struct Field {
    pub label: String,
    /// May the answer be seen while it is typed?
    pub echo: bool,
}

/// The box for saving. It is off at first.
pub struct Offer {
    pub label: &'static str,
    /// Where it is saved, if that is not what one expects.
    pub note: Option<String>,
}

/// No `Debug`: these are secrets.
pub struct Answers {
    /// One for each field.
    pub values: Vec<SecretString>,
    pub save: bool,
}

type Answer = Box<dyn FnOnce(Option<Answers>, &mut Window, &mut App)>;

/// A question on the screen.
pub struct Opened {
    dialog: DialogId,
    view: Entity<LoginDialog>,
}

pub struct LoginDialog {
    form: Form,
    inputs: Vec<Entity<InputState>>,
    save: bool,
    typing: Rc<Typing>,
    /// Gone after the first answer.
    answer: Option<Answer>,
    /// The login is over, and the dialog has no fields.
    ended: bool,
    /// Takes the keys then.
    focus: FocusHandle,
    _enter: Vec<Subscription>,
}

/// `answer` gets None if the user does not want to answer. It has to close the dialog.
pub fn open(
    form: Form,
    window: &mut Window,
    cx: &mut App,
    answer: impl FnOnce(Option<Answers>, &mut Window, &mut App) + 'static,
) -> Opened {
    let title = SharedString::from(form.title.clone());
    let view = cx.new(|cx| LoginDialog::new(form, Box::new(answer), window, cx));
    let first = view.read(cx).inputs.first().cloned();
    let focus = Cell::new(first);
    let shown = view.clone();
    let view = Rc::new(view);
    let dialog = window.open_dialog(cx, move |dialog, window, cx| {
        // Only once: later it would take the keyboard from another field.
        if let Some(first) = focus.take() {
            first.update(cx, |field, cx| field.focus(window, cx));
        }
        let closed = view.clone();
        dialog
            .width(px(460.))
            .title(title.clone())
            // An answer must not go with a click next to the dialog.
            .overlay_closable(false)
            // Enter in a field also asks the dialog to close.
            .on_ok(|_, _, _| false)
            .on_close(move |_, window, cx| closed.update(cx, |view, cx| view.cancel(window, cx)))
            .child((*view).clone())
    });
    Opened {
        dialog,
        view: shown,
    }
}

impl LoginDialog {
    fn new(form: Form, answer: Answer, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let fields = form.fields.iter();
        let inputs: Vec<_> = fields
            .map(|field| cx.new(|cx| InputState::new(window, cx).masked(!field.echo)))
            .collect();
        let enter = inputs.iter().enumerate().map(|(index, input)| {
            cx.subscribe_in(
                input,
                window,
                move |view, _, event, window, cx| match event {
                    InputEvent::PressEnter { .. } => view.enter(index, window, cx),
                    InputEvent::Change => view.typed(window, cx),
                    _ => {}
                },
            )
        });
        Self {
            _enter: enter.collect(),
            typing: match form.is_unexpected {
                true => Typing::watch(cx),
                false => Typing::expected(),
            },
            form,
            inputs,
            save: false,
            answer: Some(answer),
            ended: false,
            focus: cx.focus_handle(),
        }
    }

    /// What goes on without a pause since before the question was meant for the terminal.
    fn typed(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.typing.text() {
            self.clear(window, cx);
        }
    }

    /// Goes to the next field, and from the last one to the server.
    fn enter(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.typing.is_too_fresh() {
            return;
        }
        match self.inputs.get(index + 1).cloned() {
            Some(next) => next.update(cx, |field, cx| field.focus(window, cx)),
            None => self.submit(window, cx),
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The dialog can come while the user types something else.
        if self.typing.is_too_fresh() {
            return;
        }
        let is_empty = |field: &&Entity<InputState>| field.read(cx).text().len() == 0;
        if !self.form.may_be_empty
            && let Some(empty) = self.inputs.iter().find(is_empty).cloned()
        {
            return empty.update(cx, |field, cx| field.focus(window, cx));
        }
        let text = |field: &Entity<InputState>| field.read(cx).text().to_string().into();
        let values = self.inputs.iter().map(text).collect();
        let save = self.save;
        self.give(Some(Answers { values, save }), window, cx);
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.give(None, window, cx);
    }

    /// Also what "undo" remembers.
    fn clear(&self, window: &mut Window, cx: &mut Context<Self>) {
        for input in &self.inputs {
            input.update(cx, |input, cx| input.set_value("", window, cx));
        }
    }

    fn give(&mut self, answers: Option<Answers>, window: &mut Window, cx: &mut Context<Self>) {
        self.clear(window, cx);
        if let Some(answer) = self.answer.take() {
            window.defer(cx, move |window, cx| answer(answers, window, cx));
        }
    }
}
