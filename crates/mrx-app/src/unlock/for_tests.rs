//! What the tests of the window need from the field of the password.

use gpui_kit::{App, Context, Window};

use super::Unlock;

impl Unlock {
    pub fn password_len(&self, cx: &App) -> usize {
        self.password.read(cx).text().len()
    }

    pub fn type_password(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.password
            .update(cx, |field, cx| field.set_value(text.to_owned(), window, cx));
    }
}
