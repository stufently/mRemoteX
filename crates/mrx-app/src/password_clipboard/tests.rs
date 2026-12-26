//! A clipboard for the tests of the window, and the one of Windows.

#[cfg(windows)]
mod system;

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{Global, TestAppContext};
use secrecy::{ExposeSecret as _, SecretString};

use super::{CopyError, PasswordClipboard, Ticket};

#[derive(Default)]
struct State {
    text: Option<String>,
    number: u32,
    busy: bool,
    cleared: u32,
}

#[derive(Clone, Default)]
pub struct FakeClipboard(Rc<RefCell<State>>);

impl Global for FakeClipboard {}

impl FakeClipboard {
    /// Before the window opens.
    pub fn install(cx: &mut TestAppContext) -> Self {
        let clipboard = Self::default();
        cx.set_global(clipboard.clone());
        clipboard
    }

    /// Another program copies something.
    pub fn set(&self, text: &str) {
        let mut state = self.0.borrow_mut();
        state.text = Some(text.to_owned());
        state.number += 1;
    }

    pub fn set_busy(&self, busy: bool) {
        self.0.borrow_mut().busy = busy;
    }

    pub fn text(&self) -> Option<String> {
        self.0.borrow().text.clone()
    }

    pub fn cleared(&self) -> u32 {
        self.0.borrow().cleared
    }
}

impl PasswordClipboard for FakeClipboard {
    fn put(&self, password: &SecretString, state: u32) -> Result<Ticket, CopyError> {
        if self.0.borrow().busy {
            return Err(CopyError::Busy);
        }
        if self.state() != state {
            return Err(CopyError::Changed);
        }
        self.set(password.expose_secret());
        Ok(Ticket(self.state()))
    }

    fn clear(&self, ticket: Ticket) -> Result<(), CopyError> {
        let mut state = self.0.borrow_mut();
        if state.busy {
            return Err(CopyError::Busy);
        }
        if state.number == ticket.0 {
            state.text = None;
            state.number += 1;
            state.cleared += 1;
        }
        Ok(())
    }

    fn state(&self) -> u32 {
        self.0.borrow().number
    }
}
