//! The fields and buttons of the connect form.

use std::path::{Path, PathBuf};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, EventEmitter, Pixels, Subscription, Window, px};
use secrecy::SecretString;

use super::FormInput;
use crate::strings;
use crate::visible::visible_text;

/// How many sessions "Connect ×10" starts.
const MANY: usize = 10;

/// The user wants to connect. The input is not checked yet.
pub struct Connect {
    pub input: FormInput,
    pub count: usize,
}

/// A server from the tree. Its saved password does not come here.
pub struct Target {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub key: Option<PathBuf>,
}

pub struct ConnectForm {
    host: Entity<InputState>,
    port: Entity<InputState>,
    user: Entity<InputState>,
    key_path: Entity<InputState>,
    secret: Entity<InputState>,
    _enter: [Subscription; 5],
}

impl EventEmitter<Connect> for ConnectForm {}

impl ConnectForm {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut field = |placeholder: &'static str, masked| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(placeholder)
                    .masked(masked)
            })
        };
        let host = field(strings::HOST_EXAMPLE, false);
        let port = field(strings::PORT_EXAMPLE, false);
        let user = field(strings::USER_EXAMPLE, false);
        let key_path = field(strings::KEY_FILE_EXAMPLE, false);
        let secret = field("", true);
        let enter = [&host, &port, &user, &key_path, &secret].map(|field| {
            cx.subscribe(field, |form, _, event: &InputEvent, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    form.submit(1, cx);
                }
            })
        });
        Self {
            host,
            port,
            user,
            key_path,
            secret,
            _enter: enter,
        }
    }

    /// Puts the cursor into the first field.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.host.update(cx, |host, cx| host.focus(window, cx));
    }

    /// The user only has to type the password.
    pub fn fill(&self, target: &Target, window: &mut Window, cx: &mut App) {
        let key = target.key.as_deref().map(Path::to_string_lossy);
        for (field, text) in [
            (&self.host, target.host.clone()),
            (&self.port, target.port.to_string()),
            (&self.user, target.user.clone()),
            (&self.key_path, key.unwrap_or_default().into_owned()),
            (&self.secret, String::new()),
        ] {
            let text = visible_text(&text);
            field.update(cx, |field, cx| field.set_value(text, window, cx));
        }
        self.secret
            .update(cx, |secret, cx| secret.focus(window, cx));
    }

    /// Forgets the secret, also what "undo" remembers of it.
    pub fn clear_secret(&self, window: &mut Window, cx: &mut App) {
        self.secret
            .update(cx, |secret, cx| secret.set_value("", window, cx));
    }

    #[cfg(test)]
    pub fn secret_len(&self, cx: &App) -> usize {
        self.secret.read(cx).text().len()
    }

    fn submit(&mut self, count: usize, cx: &mut Context<Self>) {
        let text = |field: &Entity<InputState>| field.read(cx).text().to_string();
        let input = FormInput {
            host: text(&self.host),
            port: text(&self.port),
            user: text(&self.user),
            key_path: text(&self.key_path),
            secret: SecretString::from(text(&self.secret)),
        };
        cx.emit(Connect { input, count });
    }
}

impl Render for ConnectForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let field = |id: &'static str, label: &'static str, state, width: Pixels| {
            v_flex()
                .gap_1()
                .flex_grow(1.)
                .w(width)
                .child(Label::new(label).id(label).text_xs().text_color(muted))
                .child(Input::new(state).id(id).aria_label(label))
        };
        h_flex()
            .flex_wrap()
            .items_end()
            .gap_2()
            .child(field("host", strings::HOST, &self.host, px(150.)))
            .child(field("port", strings::PORT, &self.port, px(76.)).flex_grow(0.))
            .child(field("user", strings::USER, &self.user, px(100.)))
            .child(field("key", strings::KEY_FILE, &self.key_path, px(220.)))
            .child(field("secret", strings::SECRET, &self.secret, px(140.)))
            .child(
                Button::new("connect")
                    .primary()
                    .label(strings::CONNECT)
                    .on_click(cx.listener(|form, _, _, cx| form.submit(1, cx))),
            )
            .child(
                Button::new("connect-many")
                    .label(strings::CONNECT_MANY)
                    .on_click(cx.listener(|form, _, _, cx| form.submit(MANY, cx))),
            )
    }
}
