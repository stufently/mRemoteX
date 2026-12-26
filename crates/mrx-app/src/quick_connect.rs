//! The login of a quick connection. It asks every time: nothing of the answer is saved but the
//! server itself, if the user wants that.

mod view;

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, SharedString, Subscription, Window, px};
use mrx_ssh::AuthMethod;
use secrecy::{ExposeSecret as _, SecretString};

use crate::double_click::Shown;
use crate::strings;
use crate::visible::visible_text;

/// What is known already.
pub struct Known {
    /// Safe to show.
    pub address: String,
    pub user: String,
    pub key_file: Option<PathBuf>,
}

/// What the user has typed. No `Debug`: there is a secret in it.
pub struct Chosen {
    pub user: String,
    pub key_file: Option<PathBuf>,
    secret: SecretString,
    pub to_tree: bool,
}

impl Chosen {
    /// None: no user. With a key file the secret is its passphrase. An empty one is asked for
    /// when the login needs it.
    fn new(user: &str, key_file: &str, secret: SecretString, to_tree: bool) -> Option<Self> {
        // "Copy as path" in the Windows Explorer puts the path in quotes.
        let key_file = key_file.trim().trim_matches('"');
        let user = user.trim();
        (!user.is_empty()).then(|| Self {
            user: user.to_owned(),
            key_file: (!key_file.is_empty()).then(|| PathBuf::from(key_file)),
            secret,
            to_tree,
        })
    }

    pub fn auth(&self) -> AuthMethod {
        let secret = (!self.secret.expose_secret().is_empty()).then(|| self.secret.clone());
        match &self.key_file {
            Some(path) => AuthMethod::KeyFiles {
                paths: vec![path.clone()],
                passphrase: secret,
            },
            None => AuthMethod::Password(secret),
        }
    }
}

type Then = Box<dyn FnOnce(Chosen, &mut Window, &mut App)>;

struct QuickLogin {
    user: Entity<InputState>,
    key_file: Entity<InputState>,
    secret: Entity<InputState>,
    to_tree: bool,
    problem: Option<SharedString>,
    shown: Shown,
    then: Option<Then>,
    dialog: Rc<Cell<Option<DialogId>>>,
    _enter: [Subscription; 3],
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
        let enter = fields.each_ref().map(|field| {
            cx.subscribe_in(field, window, |form, _, event, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    form.connect(window, cx);
                }
            })
        });
        let [user, key_file, secret] = fields;
        Self {
            user,
            key_file,
            secret,
            to_tree: false,
            problem: None,
            shown: Shown::now(),
            then: Some(then),
            dialog,
            _enter: enter,
        }
    }

    /// Also what "undo" remembers.
    fn forget(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.secret
            .update(cx, |secret, cx| secret.set_value("", window, cx));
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

#[cfg(test)]
mod tests;
