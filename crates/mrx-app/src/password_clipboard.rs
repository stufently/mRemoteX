//! A saved password on the clipboard, for a short time.

#[cfg(windows)]
mod windows;

use std::rc::Rc;

use gpui_kit::{App, Window};
use secrecy::SecretString;

pub trait PasswordClipboard {
    /// Only over what was there when `state` had this number.
    fn put(&self, password: &SecretString, state: u32) -> Result<Ticket, CopyError>;
    /// Clears it only if it still has our value.
    fn clear(&self, ticket: Ticket) -> Result<(), CopyError>;
    /// Another number after every change by any program.
    fn state(&self) -> u32;
}

/// The state of the clipboard with the password in it, and not the password.
#[derive(Clone, Copy)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Ticket(u32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum CopyError {
    NothingSaved,
    /// Another program has it open. Trying again can help.
    Busy,
    /// Another program has put something newer there.
    Changed,
    Failed,
}

/// The window must live as long as the clipboard is used.
pub fn of_window(window: &Window, cx: &App) -> Rc<dyn PasswordClipboard> {
    #[cfg(test)]
    if let Some(clipboard) = cx.try_global::<tests::FakeClipboard>().cloned() {
        return Rc::new(clipboard);
    }
    #[cfg(windows)]
    if let Some(owner) = crate::clipboard::windows::handle(window) {
        return Rc::new(windows::WindowsClipboard::new(owner));
    }
    let _ = (window, cx);
    Rc::new(NoClipboard)
}

/// Without the formats of Windows the password would stay in the history of the clipboard.
struct NoClipboard;

impl PasswordClipboard for NoClipboard {
    fn put(&self, _: &SecretString, _: u32) -> Result<Ticket, CopyError> {
        Err(CopyError::Failed)
    }

    fn clear(&self, _: Ticket) -> Result<(), CopyError> {
        Ok(())
    }

    fn state(&self) -> u32 {
        0
    }
}

#[cfg(test)]
pub mod tests;
