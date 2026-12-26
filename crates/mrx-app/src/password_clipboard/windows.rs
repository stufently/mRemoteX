//! The clipboard of Windows with a password in it.

use secrecy::{ExposeSecret as _, SecretString};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows_sys::core::PCWSTR;
use windows_sys::w;
use zeroize::Zeroizing;

use super::{CopyError, PasswordClipboard, Ticket};
use crate::clipboard::windows::{CF_UNICODETEXT, Memory, OpenedClipboard, owner, sequence};

/// Each keeps the text out of the history of the clipboard, out of the cloud, or away from
/// programs that watch the clipboard. The value is a DWORD of 0; the first one takes any.
pub const FORMATS: [PCWSTR; 3] = [
    w!("ExcludeClipboardContentFromMonitorProcessing"),
    w!("CanIncludeInClipboardHistory"),
    w!("CanUploadToCloudClipboard"),
];

pub struct WindowsClipboard {
    /// Without a window, Windows takes nothing after `EmptyClipboard`.
    owner: HWND,
}

impl WindowsClipboard {
    /// `owner` is a window of this thread.
    pub fn new(owner: HWND) -> Self {
        Self { owner }
    }

    /// A password without one of the formats would stay somewhere, so it is all or nothing.
    pub fn put_with(
        &self,
        formats: &[u32],
        password: &SecretString,
        state: u32,
    ) -> Result<Ticket, CopyError> {
        let text = utf16(password.expose_secret());
        let open = OpenedClipboard::open(self.owner).ok_or(CopyError::Busy)?;
        // Nobody else can change it from here on.
        if open.sequence() != state {
            return Err(CopyError::Changed);
        }
        if !open.empty() {
            return Err(CopyError::Failed);
        }
        let set = |format, data: Option<Memory>| data.is_some_and(|data| open.set(format, data));
        let kept_private = formats
            .iter()
            .all(|&format| format != 0 && set(format, Memory::with(&[0_u32])));
        if !kept_private || !set(CF_UNICODETEXT, Memory::with(&text)) {
            open.empty();
            return Err(CopyError::Failed);
        }
        drop(open);
        // Windows can count again when the clipboard is closed.
        let ticket = Ticket(sequence());
        // Another program was faster: the password is not there any more.
        if owner() != self.owner {
            return Err(CopyError::Failed);
        }
        Ok(ticket)
    }
}

impl PasswordClipboard for WindowsClipboard {
    fn put(&self, password: &SecretString, state: u32) -> Result<Ticket, CopyError> {
        self.put_with(&formats(), password, state)
    }

    fn clear(&self, ticket: Ticket) -> Result<(), CopyError> {
        let open = OpenedClipboard::open(self.owner).ok_or(CopyError::Busy)?;
        // Nobody else can change it from here on.
        if open.sequence() != ticket.0 || owner() != self.owner {
            return Ok(());
        }
        match open.empty() {
            true => Ok(()),
            false => Err(CopyError::Failed),
        }
    }

    fn state(&self) -> u32 {
        sequence()
    }
}

/// 0 for a name that Windows does not take.
pub fn formats() -> [u32; 3] {
    // SAFETY: the names end with NUL.
    FORMATS.map(|name| unsafe { RegisterClipboardFormatW(name) })
}

/// With a zero at the end. The room is there at once: a vector that grows leaves copies.
fn utf16(text: &str) -> Zeroizing<Vec<u16>> {
    let mut units = Zeroizing::new(Vec::with_capacity(text.len() + 1));
    units.extend(text.encode_utf16());
    units.push(0);
    units
}
