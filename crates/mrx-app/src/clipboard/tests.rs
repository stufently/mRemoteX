//! Copying while another program has the clipboard.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{AnyWindowHandle, Context, Global, TestAppContext, Window, WindowOptions, div};

use super::*;

mod held;
#[cfg(windows)]
pub mod system;

pub use self::held::HeldClipboard;

type Try = dyn FnMut(&str) -> Attempt;

/// Takes the place of the clipboard for `copy`.
#[derive(Clone)]
pub struct TestClipboard(Rc<RefCell<Try>>);

impl Global for TestClipboard {}

impl TestClipboard {
    pub fn install(attempt: impl FnMut(&str) -> Attempt + 'static, cx: &mut TestAppContext) {
        cx.set_global(Self(Rc::new(RefCell::new(attempt))));
    }

    pub fn attempt(&self, text: &str) -> Attempt {
        (self.0.borrow_mut())(text)
    }
}

pub fn wait(milliseconds: u64, cx: &mut TestAppContext) {
    // Step by step: every try waits for a timer of its own.
    for _ in 0..milliseconds / 10 {
        cx.executor().advance_clock(Duration::from_millis(10));
        cx.run_until_parked();
    }
}

/// The window thread does nothing for so long, and then everything at once.
fn block(milliseconds: u64, cx: &mut TestAppContext) {
    let clock = cx.dispatcher.scheduler().clock();
    clock.advance(Duration::from_millis(milliseconds));
    cx.run_until_parked();
}

pub fn notices(window: AnyWindowHandle, cx: &mut TestAppContext) -> usize {
    let count = cx.update_window(window, |_, window, cx| window.notifications(cx).len());
    count.unwrap()
}

struct Empty;

impl Render for Empty {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

async fn open(cx: &mut TestAppContext) -> AnyWindowHandle {
    let opened = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Empty))
    });
    let (window, _) = opened.await.unwrap();
    cx.run_until_parked();
    window
}

/// Copies and counts in `done` how often `copied` was called.
fn copy_in(window: AnyWindowHandle, text: &str, done: &Rc<Cell<u32>>, cx: &mut TestAppContext) {
    let done = done.clone();
    let text = text.to_owned();
    let copied = move |_: &mut Window, _: &mut App| done.set(done.get() + 1);
    cx.update_window(window, |_, window, cx| copy(text, window, cx, copied))
        .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
async fn copying_waits_until_the_clipboard_is_free(cx: &mut TestAppContext) {
    let (window, done) = (open(cx).await, Rc::default());
    let clipboard = HeldClipboard::install(cx);
    copy_in(window, "text", &done, cx);
    wait(80, cx);
    assert_eq!(done.get(), 0, "nothing is copied yet");
    clipboard.held.set(false);
    wait(100, cx);
    assert_eq!(*clipboard.copied.borrow(), ["text"]);
    assert_eq!(done.get(), 1);
    wait(2000, cx);
    assert_eq!(clipboard.copied.borrow().len(), 1, "it is copied once");
    assert_eq!(notices(window, cx), 0);
}

#[gpui_kit::test]
async fn a_clipboard_that_stays_busy_is_reported(cx: &mut TestAppContext) {
    let (window, done) = (open(cx).await, Rc::default());
    let clipboard = HeldClipboard::install(cx);
    copy_in(window, "text", &done, cx);
    wait(900, cx);
    assert_eq!(notices(window, cx), 0, "there is still time");
    wait(200, cx);
    assert_eq!(notices(window, cx), 1);
    // The user has been told that nothing was copied. It must stay so.
    clipboard.held.set(false);
    wait(2000, cx);
    assert!(clipboard.copied.borrow().is_empty());
    assert_eq!(done.get(), 0);
}

/// The window was blocked. Nobody expects this text in the clipboard any more.
#[gpui_kit::test]
async fn there_is_no_try_after_the_limit(cx: &mut TestAppContext) {
    let (window, done) = (open(cx).await, Rc::default());
    let clipboard = HeldClipboard::install(cx);
    copy_in(window, "text", &done, cx);
    clipboard.held.set(false);
    block(3000, cx);
    assert!(clipboard.copied.borrow().is_empty());
    assert_eq!(done.get(), 0);
    assert_eq!(notices(window, cx), 1);
}

#[gpui_kit::test]
async fn the_limit_counts_from_the_copy(cx: &mut TestAppContext) {
    let window = open(cx).await;
    let clipboard = HeldClipboard::install(cx);
    let start = |_, window: &mut Window, cx: &mut App| {
        copy("text".into(), window, cx, |_, _| {});
    };
    cx.update_window(window, start).unwrap();
    // Nothing else has run since the first try.
    block(900, cx);
    wait(200, cx);
    assert_eq!(notices(window, cx), 1);
    assert!(clipboard.copied.borrow().is_empty());
}

#[gpui_kit::test]
async fn a_new_copy_ends_the_tries_of_the_old_one(cx: &mut TestAppContext) {
    let (window, done) = (open(cx).await, Rc::default());
    let clipboard = HeldClipboard::install(cx);
    copy_in(window, "old", &done, cx);
    wait(100, cx);
    copy_in(window, "new", &done, cx);
    wait(100, cx);
    clipboard.held.set(false);
    wait(2000, cx);
    assert_eq!(*clipboard.copied.borrow(), ["new"]);
    assert_eq!(done.get(), 1);

    // The same if the new one needs no second try.
    clipboard.held.set(true);
    copy_in(window, "old", &done, cx);
    clipboard.held.set(false);
    copy_in(window, "newest", &done, cx);
    wait(2000, cx);
    assert_eq!(*clipboard.copied.borrow(), ["new", "newest"]);
    assert_eq!(notices(window, cx), 0);
}

#[gpui_kit::test]
async fn newer_text_of_another_program_stays(cx: &mut TestAppContext) {
    let (window, done) = (open(cx).await, Rc::default());
    let clipboard = HeldClipboard::install(cx);
    copy_in(window, "text", &done, cx);
    clipboard.changed.set(true);
    clipboard.held.set(false);
    wait(100, cx);
    assert_eq!(notices(window, cx), 1, "the user is told");
    clipboard.changed.set(false);
    wait(2000, cx);
    assert!(clipboard.copied.borrow().is_empty());
    assert_eq!(done.get(), 0);
}
