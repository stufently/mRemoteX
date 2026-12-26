//! A saved password on the clipboard, and its end there.

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{Context, EventEmitter, Global, Task};
use mrx_core::{NodeId, Secret};

use super::Workspace;
use crate::clipboard::{LIMIT, PAUSE};
use crate::password_clipboard::{CopyError, PasswordClipboard, Ticket};

/// The question before a copy says the same.
pub const CLEAR_AFTER: Duration = Duration::from_secs(30);
/// How long to wait between two tries after the user knows that it does not work.
const LATER: Duration = Duration::from_secs(1);

/// The time is over, and another program does not let go of the clipboard.
pub struct NotCleared;

impl EventEmitter<NotCleared> for Workspace {}

/// The program ends, and the password is still there.
pub struct LeftBehind;

impl Global for LeftBehind {}

pub struct Copying {
    clipboard: Rc<dyn PasswordClipboard>,
    /// Of the last copy. None: there is nothing of ours.
    ticket: Option<Ticket>,
    clear: Option<Task<()>>,
}

impl Copying {
    pub fn new(clipboard: Rc<dyn PasswordClipboard>) -> Self {
        Self {
            clipboard,
            ticket: None,
            clear: None,
        }
    }

    /// One try.
    fn clear(&mut self) -> Result<(), CopyError> {
        if let Some(ticket) = self.ticket {
            self.clipboard.clear(ticket)?;
            self.ticket = None;
        }
        Ok(())
    }
}

impl Workspace {
    /// One try, after the user has agreed. The password goes from the saved ones straight to
    /// the clipboard; the window never gets it. `state`: of the clipboard at the wish to copy.
    pub fn copy_password(
        &mut self,
        id: NodeId,
        state: u32,
        cx: &mut Context<Self>,
    ) -> Result<(), CopyError> {
        let settings = self.document.tree.resolve(id);
        let Some(Secret::Saved(saved)) = settings.map(|settings| settings.password.value) else {
            return Err(CopyError::NothingSaved);
        };
        let password = self.document.secrets.get(saved);
        let password = password.ok_or(CopyError::NothingSaved)?;
        // After an error the last copy can still be there, and its time goes on.
        self.copying.ticket = Some(self.copying.clipboard.put(password, state)?);
        self.copying.clear = Some(cx.spawn(async move |this, cx| {
            let clock = cx.background_executor().clone();
            clock.timer(CLEAR_AFTER).await;
            let start = clock.now();
            let mut told = false;
            loop {
                match this.update(cx, |this, _| this.copying.clear()) {
                    Ok(Err(_)) => {}
                    Ok(Ok(())) | Err(_) => return,
                }
                if !told && clock.now() - start >= LIMIT {
                    told = true;
                    let _ = this.update(cx, |_, cx| cx.emit(NotCleared));
                }
                clock.timer(if told { LATER } else { PAUSE }).await;
            }
        }));
        Ok(())
    }

    /// Changes when any program changes the clipboard.
    pub fn clipboard_state(&self) -> u32 {
        self.copying.clipboard.state()
    }

    /// At the end of the program, while the window is still there: Windows gives the clipboard
    /// only to a window. Waits a moment for another program.
    pub fn clear_password_now(&mut self, cx: &mut Context<Self>) {
        let tries = LIMIT.as_millis() / PAUSE.as_millis();
        for _ in 0..tries {
            if self.copying.clear().is_ok() {
                return;
            }
            std::thread::sleep(PAUSE);
        }
        cx.set_global(LeftBehind);
    }
}
