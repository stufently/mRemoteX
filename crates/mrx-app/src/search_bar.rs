//! The line over a terminal with the text to look for. `terminal_view/search.rs` looks for it.
//! The text is neither saved nor shown anywhere else.

use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Escape, Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, ClickEvent, Context, Entity, EventEmitter, KeyBinding, Subscription, Task,
    TestSupportExt as _, Window, actions, div, px,
};
use mrx_term::SearchDirection;

use crate::terminal_view::{Searched, TerminalView};
use crate::{readable, strings};

const KEY_CONTEXT: &str = "Find";
/// Nobody wants the matches of every letter.
pub const TYPING_PAUSE: Duration = Duration::from_millis(150);

actions!(find, [FindOlder, FindNewer, CloseFind]);

pub fn init(cx: &mut App) {
    // Only here: in the terminal these keys are for the program. Enter comes from the field.
    let context = Some(KEY_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("f3", FindOlder, context),
        KeyBinding::new("shift-f3", FindNewer, context),
        KeyBinding::new("escape", CloseFind, context),
    ]);
}

/// The user does not want it any more.
pub struct Closed;

impl EventEmitter<Closed> for SearchBar {}

pub struct SearchBar {
    view: Entity<TerminalView>,
    text: Entity<InputState>,
    last: Option<Searched>,
    /// The text has just changed, and the search for it has not begun.
    typing: Option<Task<()>>,
    _events: [Subscription; 2],
}

impl SearchBar {
    pub fn new(view: Entity<TerminalView>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = cx.new(|cx| InputState::new(window, cx).placeholder(strings::FIND_IN_TERMINAL));
        let events = [
            cx.subscribe(&text, |this, _, event, cx| match event {
                InputEvent::Change => this.wait_for_a_pause(cx),
                InputEvent::PressEnter { shift: false, .. } => {
                    this.find(SearchDirection::Older, cx);
                }
                InputEvent::PressEnter { shift: true, .. } => {
                    this.find(SearchDirection::Newer, cx);
                }
                InputEvent::Focus | InputEvent::Blur => {}
            }),
            cx.subscribe(&view, |this, _, end: &Searched, cx| {
                this.last = Some(*end);
                cx.notify();
            }),
        ];
        Self {
            view,
            text,
            last: None,
            typing: None,
            _events: events,
        }
    }

    /// The next letter begins another text.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.text.update(cx, |text, cx| {
            text.focus(window, cx);
            text.select_all(window, cx);
        });
    }

    fn wait_for_a_pause(&mut self, cx: &mut Context<Self>) {
        self.last = None;
        self.view.update(cx, |view, _| view.stop_search());
        self.typing = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(TYPING_PAUSE).await;
            // An error means that the search is closed.
            let _ = this.update(cx, |this, cx| this.find_new(cx));
        }));
        cx.notify();
    }

    fn find_new(&mut self, cx: &mut Context<Self>) {
        self.typing = None;
        let text = self.text.read(cx).text().to_string();
        self.view.update(cx, |view, cx| view.search_for(text, cx));
    }

    fn find(&mut self, direction: SearchDirection, cx: &mut Context<Self>) {
        if self.typing.is_some() {
            self.find_new(cx);
            return;
        }
        let text = self.text.read(cx).text().to_string();
        if !text.is_empty() {
            self.view
                .update(cx, |view, cx| view.search_on(text, direction, cx));
        }
    }

    fn button(
        &self,
        (id, icon, name): (&'static str, IconName, &'static str),
        act: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &Context<Self>,
    ) -> Button {
        let act = move |this: &mut Self,
                        event: &ClickEvent,
                        window: &mut Window,
                        cx: &mut Context<Self>| {
            act(this, cx);
            if !matches!(event, ClickEvent::Keyboard(_)) {
                this.text.update(cx, |text, cx| text.focus(window, cx));
            }
        };
        Button::new(id)
            .ghost()
            .xsmall()
            .icon(icon)
            .tooltip(name)
            .on_click(cx.listener(act))
    }
}

impl Render for SearchBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let result = match self.last {
            None | Some(Searched::Found) => None,
            Some(Searched::FoundFromTheOtherEnd) => Some(strings::FOUND_FROM_THE_OTHER_END),
            Some(Searched::Nothing) => Some(strings::NO_MATCHES),
        };
        let hint = self.view.read(cx).is_alternate();
        let hint = hint.then_some(strings::ONLY_THE_SCREEN);
        let texts = [("find-result", result), ("find-hint", hint)];
        let texts = texts.into_iter().filter_map(|(id, text)| {
            let line = readable::line(id, text?);
            Some(line.test_support())
        });
        let older = ("find-older", IconName::ChevronUp, strings::FIND_OLDER);
        let newer = ("find-newer", IconName::ChevronDown, strings::FIND_NEWER);
        let close = ("find-close", IconName::Close, strings::CLOSE_FIND);
        // Always one line: the terminal must not change its size with each result.
        h_flex()
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(|this, _: &FindOlder, _, cx| {
                this.find(SearchDirection::Older, cx);
            }))
            .on_action(cx.listener(|this, _: &FindNewer, _, cx| {
                this.find(SearchDirection::Newer, cx);
            }))
            .on_action(cx.listener(|_, _: &CloseFind, _, cx| cx.emit(Closed)))
            // The field takes the key first and passes on its own action.
            .on_action(cx.listener(|_, _: &Escape, _, cx| cx.emit(Closed)))
            .flex_shrink_0()
            .gap_2()
            .px_2()
            .py_1()
            .text_sm()
            .border_y_1()
            .border_color(cx.theme().border)
            .child(
                div().w(px(280.)).min_w(px(80.)).child(
                    Input::new(&self.text)
                        .id("find")
                        .xsmall()
                        .aria_label(strings::FIND_IN_TERMINAL)
                        .prefix(Icon::new(IconName::Search).xsmall()),
                ),
            )
            .child(self.button(older, |this, cx| this.find(SearchDirection::Older, cx), cx))
            .child(self.button(newer, |this, cx| this.find(SearchDirection::Newer, cx), cx))
            .children(texts)
            .child(div().flex_1())
            .child(self.button(close, |_, cx| cx.emit(Closed), cx))
    }
}
