//! Copying while another program has the clipboard.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyWindowHandle, Context, Global, TestAppContext, Window, WindowOptions, div};

use super::*;

#[cfg(windows)]
mod system;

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

/// A clipboard that another program can hold.
#[derive(Clone, Default)]
pub struct HeldClipboard {
    pub held: Rc<Cell<bool>>,
    changed: Rc<Cell<bool>>,
    /// Everything that was copied.
    pub copied: Rc<RefCell<Vec<String>>>,
}

impl HeldClipboard {
    pub fn install(cx: &mut TestAppContext) -> Self {
        let clipboard = Self::default();
        clipboard.held.set(true);
        let used = clipboard.clone();
        TestClipboard::install(
            move |text| {
                if used.held.get() {
                    return Attempt::Busy;
                }
                if used.changed.get() {
                    return Attempt::Changed;
                }
                used.copied.borrow_mut().push(text.to_owned());
                Attempt::Done
            },
            cx,
        );
        clipboard
    }
}

pub fn wait(milliseconds: u64, cx: &mut TestAppContext) {
    // Step by step: every try waits for a timer of its own.
    for _ in 0..milliseconds / 10 {
        cx.executor().advance_clock(Duration::from_millis(10));
        cx.run_until_parked();
    }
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
