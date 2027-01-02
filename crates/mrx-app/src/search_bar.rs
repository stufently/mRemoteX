//! The field over a corner of a terminal with the text to look for. `terminal_view/search.rs` looks
//! for it. The text is neither saved nor shown anywhere else.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Escape, Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, ClickEvent, Context, Entity, EventEmitter, KeyBinding, Pixels, Subscription,
    TestSupportExt as _, Window, actions, div, px,
};
use mrx_term::SearchDirection;

use crate::terminal_view::{Searched, TerminalView};
use crate::{readable, strings};

const KEY_CONTEXT: &str = "Find";
const HEIGHT: Pixels = px(34.);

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
    pub text: Entity<InputState>,
    last: Option<Searched>,
    /// How many searches have ended.
    ends: usize,
    /// No search for this text has come to its end.
    is_new: bool,
    /// The match is where the field would be at the top.
    at_bottom: bool,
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
                this.ends += 1;
                this.is_new = false;
                this.make_room(cx);
                cx.notify();
            }),
        ];
        Self {
            view,
            text,
            last: None,
            ends: 0,
            is_new: false,
            at_bottom: false,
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
        self.is_new = true;
        let text = self.text.read(cx).text().to_string();
        self.view.update(cx, |view, cx| view.search_soon(text, cx));
        cx.notify();
    }

    fn find(&mut self, direction: SearchDirection, cx: &mut Context<Self>) {
        let text = self.text.read(cx).text().to_string();
        let is_new = self.is_new;
        self.view.update(cx, |view, cx| match is_new {
            true => view.search_for(text, direction, cx),
            false if text.is_empty() => {}
            false => view.search_on(text, direction, cx),
        });
    }

    /// Only if it must: the buttons are not to run away from the pointer.
    fn make_room(&mut self, cx: &Context<Self>) {
        let [top, bottom] = self.view.read(cx).is_match_near(HEIGHT);
        match self.at_bottom {
            false if top && !bottom => self.at_bottom = true,
            true if bottom && !top => self.at_bottom = false,
            _ => {}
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
        let says = |text| readable::spoken_line("find-result", self.ends, text).test_support();
        let result = match self.last {
            None | Some(Searched::Found) => None,
            Some(Searched::FoundFromTheOtherEnd) => Some(says(strings::FOUND_FROM_THE_OTHER_END)),
            Some(Searched::Nothing) => Some(says(strings::NO_MATCHES)),
        };
        let own = self.view.read(cx).is_alternate();
        let own = own.then(|| readable::line("find-hint", strings::ONLY_THE_SCREEN).test_support());
        let older = ("find-older", IconName::ChevronUp, strings::FIND_OLDER);
        let newer = ("find-newer", IconName::ChevronDown, strings::FIND_NEWER);
        let close = ("find-close", IconName::Close, strings::CLOSE_FIND);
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
            .id("find-bar")
            .test_support()
            .absolute()
            .right_0()
            .map(|this| match self.at_bottom {
                true => this.bottom_0(),
                false => this.top_0(),
            })
            // The program under it hears nothing of the mouse.
            .occlude()
            .h(HEIGHT)
            .max_w_full()
            .gap_2()
            .px_2()
            .text_sm()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .child(
                div().w(px(240.)).min_w(px(80.)).child(
                    Input::new(&self.text)
                        .id("find")
                        .xsmall()
                        .aria_label(strings::FIND_IN_TERMINAL)
                        .prefix(Icon::new(IconName::Search).xsmall()),
                ),
            )
            .child(self.button(older, |this, cx| this.find(SearchDirection::Older, cx), cx))
            .child(self.button(newer, |this, cx| this.find(SearchDirection::Newer, cx), cx))
            .children(result)
            .children(own)
            .child(self.button(close, |_, cx| cx.emit(Closed), cx))
    }
}
