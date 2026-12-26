//! The login of a quick connection. It asks every time: nothing of the answer is saved but the
//! server itself, if the user wants that.

mod chosen;
mod view;

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, SharedString, Subscription, Window, px};

use crate::double_click::Shown;
use crate::strings;
use crate::visible::visible_text;
pub use chosen::Chosen;
use chosen::key_path;

/// What is known already.
pub struct Known {
    /// Safe to show.
    pub address: String,
    pub user: String,
    pub key_file: Option<PathBuf>,
}

type Then = Box<dyn FnOnce(Chosen, &mut Window, &mut App)>;

struct QuickLogin {
    user: Entity<InputState>,
    key_file: Entity<InputState>,
    secret: Entity<InputState>,
    /// What the secret was typed for: the key file or, without one, the server.
    for_key: bool,
    to_tree: bool,
    problem: Option<SharedString>,
    shown: Shown,
    then: Option<Then>,
    dialog: Rc<Cell<Option<DialogId>>>,
    _events: [Subscription; 3],
}

/// Asks for the login. `then` is not called if the user does not want to connect.
pub fn open(
    known: Known,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(Chosen, &mut Window, &mut App) + 'static,
) {
    let dialog: Rc<Cell<Option<DialogId>>> = Rc::default();
    let opened = dialog.clone();
    let title = SharedString::from(strings::quick_title(&known.address));
    let needs_user = known.user.is_empty();
    let form = cx.new(|cx| QuickLogin::new(known, Box::new(then), dialog, window, cx));
    let first = form.read(cx);
    let first = match needs_user {
        true => first.user.clone(),
        false => first.secret.clone(),
    };
    let id = window.open_dialog(cx, move |this, _, _| {
        let closed = form.clone();
        this.width(px(460.))
            .title(title.clone())
            // What was typed must not go with a click next to the dialog.
            .overlay_closable(false)
            // Enter in a field also asks the dialog to close.
            .on_ok(|_, _, _| false)
            .on_close(move |_, window, cx| closed.update(cx, |form, cx| form.forget(window, cx)))
            .child(form.clone())
    });
    opened.set(Some(id));
    first.update(cx, |field, cx| field.focus(window, cx));
}

impl QuickLogin {
    fn new(
        known: Known,
        then: Then,
        dialog: Rc<Cell<Option<DialogId>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut field = |text: String, masked| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(text)
                    .masked(masked)
            })
        };
        let key_file = known.key_file.as_deref().unwrap_or("".as_ref());
        let fields = [
            field(visible_text(&known.user), false),
            field(key_file.to_string_lossy().into_owned(), false),
            field(String::new(), true),
        ];
        let events = fields.each_ref().map(|field| {
            cx.subscribe_in(
                field,
                window,
                |form, field, event, window, cx| match event {
                    InputEvent::PressEnter { .. } => form.connect(window, cx),
                    InputEvent::Change if *field == form.key_file => {
                        form.key_changed(window, cx);
                    }
                    InputEvent::Change if *field == form.secret => form.problem = None,
                    _ => {}
                },
            )
        });
        let [user, key_file, secret] = fields;
        Self {
            for_key: known.key_file.is_some(),
            user,
            key_file,
            secret,
            to_tree: false,
            problem: None,
            shown: Shown::now(),
            then: Some(then),
            dialog,
            _events: events,
        }
    }

    /// Also what "undo" remembers.
    fn forget(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.secret
            .update(cx, |secret, cx| secret.set_value("", window, cx));
    }

    /// A passphrase must not go to the server as a password, and a password opens no key.
    /// `true`: the user has to read that it was cleared.
    fn key_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let for_key = key_path(&self.key_file.read(cx).text().to_string()).is_some();
        let was_for_key = std::mem::replace(&mut self.for_key, for_key);
        let is_other = was_for_key != for_key;
        let is_cleared = is_other && self.secret.read(cx).text().len() > 0;
        if is_other {
            // Also an empty one: "undo" could bring the secret back.
            self.forget(window, cx);
        }
        if is_cleared {
            let text = match was_for_key {
                true => strings::PASSPHRASE_CLEARED,
                false => strings::PASSWORD_CLEARED,
            };
            self.problem = Some(text.into());
        }
        cx.notify();
        is_cleared
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.forget(window, cx);
        if let Some(dialog) = self.dialog.take() {
            window.close_dialog_by_id(dialog, cx);
        }
    }

    fn connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The Enter that has opened the dialog can still be held.
        if self.shown.is_too_fresh() {
            return;
        }
        // An input method can change a text without an event.
        if self.key_changed(window, cx) {
            return;
        }
        let text = |field: &Entity<InputState>| field.read(cx).text().to_string();
        let (user, key_file, secret) = (text(&self.user), text(&self.key_file), text(&self.secret));
        let Some(chosen) = Chosen::new(&user, &key_file, secret.into(), self.to_tree) else {
            self.problem = Some(strings::NO_USER.into());
            self.user.update(cx, |user, cx| user.focus(window, cx));
            return cx.notify();
        };
        let then = self.then.take();
        self.close(window, cx);
        if let Some(then) = then {
            window.defer(cx, move |window, cx| then(chosen, window, cx));
        }
    }
}
