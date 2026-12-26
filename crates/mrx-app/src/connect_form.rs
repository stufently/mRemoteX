//! The line for a quick connection: an address, without a server in the tree.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::h_flex;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, EventEmitter, Subscription, Window, div};

use crate::strings;

/// How many sessions "Connect ×10" starts.
const MANY: usize = 10;

/// The user wants to connect. The text is not checked yet.
pub struct Connect {
    pub address: String,
    pub count: usize,
}

pub struct ConnectForm {
    address: Entity<InputState>,
    /// For testers.
    load_test: bool,
    _enter: Subscription,
}

impl EventEmitter<Connect> for ConnectForm {}

impl ConnectForm {
    pub fn new(load_test: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let address =
            cx.new(|cx| InputState::new(window, cx).placeholder(strings::ADDRESS_EXAMPLE));
        let enter = cx.subscribe(&address, |form, _, event: &InputEvent, cx| {
            if let InputEvent::PressEnter { .. } = event {
                form.submit(1, cx);
            }
        });
        Self {
            address,
            load_test,
            _enter: enter,
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.address
            .update(cx, |address, cx| address.focus(window, cx));
    }

    pub fn clear(&self, window: &mut Window, cx: &mut App) {
        self.address
            .update(cx, |address, cx| address.set_value("", window, cx));
    }

    fn submit(&mut self, count: usize, cx: &mut Context<Self>) {
        let address = self.address.read(cx).text().to_string();
        cx.emit(Connect { address, count });
    }
}

impl Render for ConnectForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .gap_2()
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&self.address)
                        .id("address")
                        .aria_label(strings::QUICK_CONNECT),
                ),
            )
            .child(
                Button::new("connect")
                    .primary()
                    .label(strings::CONNECT)
                    .on_click(cx.listener(|form, _, _, cx| form.submit(1, cx))),
            )
            .children(self.load_test.then(|| {
                Button::new("connect-many")
                    .label(strings::CONNECT_MANY)
                    .on_click(cx.listener(|form, _, _, cx| form.submit(MANY, cx)))
            }))
    }
}
