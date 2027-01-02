//! The taskbar and the notification center. Nothing here may disturb the window or the terminals,
//! so an error ends here.

mod buttons;
mod identity;
mod number;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::{App, Task, Window};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use windows::UI::Notifications::{NotificationSetting, ToastNotificationManager};
use windows::Win32::System::Com::CoIncrementMTAUsage;
use windows::core::{HSTRING, Result};

use super::button::Button;
use super::{APP_ID, Outcome, Permission, System, Told};
use crate::clipboard;
use buttons::Hooks;

pub struct Windows {
    /// The data folder, for the icon.
    folder: PathBuf,
    new_buttons: RefCell<Option<UnboundedReceiver<()>>>,
    button: Rc<Button>,
    _hooks: Hooks,
}

impl Windows {
    /// Call it once, before the first window opens.
    pub fn new(folder: &Path) -> Self {
        // The end of the window ends COM on its thread. If nobody else has it then, Windows unloads
        // the notification library, also while a thread of the background is inside it.
        // SAFETY: needs nothing. It is meant to last until the process ends.
        let _ = unsafe { CoIncrementMTAUsage() };
        let (events, new_buttons) = unbounded_channel();
        Self {
            folder: folder.to_owned(),
            new_buttons: RefCell::new(Some(new_buttons)),
            button: Rc::default(),
            _hooks: buttons::watch(events),
        }
    }
}

impl System for Windows {
    fn prepare(&self, cx: &App) {
        let folder = self.folder.clone();
        // It can be on a slow drive.
        let writing = cx.background_executor().spawn(async move {
            // Empty: there is none.
            if folder.is_absolute() {
                let _ = identity::give_icon(APP_ID, &folder);
            }
        });
        writing.detach();
    }

    fn flash(&self, window: &Window) {
        window.request_attention();
    }

    fn show_number(&self, count: usize, window: &Window, cx: &App) {
        self.button.want(count);
        let Some(handle) = clipboard::windows::handle(window) else {
            return self.button.carry_out(&|_| Outcome::NoWindow);
        };
        let scale = window.scale_factor();
        // Not here: the taskbar is another process, and while this thread waits for it, the window
        // gets messages. In an update of GPUI they would be lost.
        let button = self.button.clone();
        cx.spawn(async move |_| {
            button.carry_out(&|count| match number::show(handle, count, scale) {
                Ok(()) => Outcome::Shown,
                Err(error) => Outcome::Failed(error.code().0),
            });
        })
        .detach();
    }

    fn told(&self) -> Told {
        self.button.last()
    }

    fn new_buttons(&self) -> Option<UnboundedReceiver<()>> {
        self.new_buttons.take()
    }

    fn permission(&self, cx: &App) -> Task<Permission> {
        cx.background_executor().spawn(async { permission(APP_ID) })
    }

    fn clear(&self, cx: &App) -> Task<()> {
        cx.background_executor().spawn(async {
            let _ = clear(APP_ID);
        })
    }
}

fn clear(app: &str) -> Result<()> {
    ToastNotificationManager::History()?.ClearWithId(&HSTRING::from(app))
}

/// Writes nothing, like `clear`.
fn permission(app: &str) -> Permission {
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(app));
    match notifier.and_then(|notifier| notifier.Setting()) {
        Ok(NotificationSetting::Enabled) => Permission::Given,
        Ok(NotificationSetting::DisabledForUser) => Permission::OffForUser,
        Ok(NotificationSetting::DisabledForApplication) => Permission::OffForProgram,
        Ok(NotificationSetting::DisabledByGroupPolicy) => Permission::OffByPolicy,
        Ok(NotificationSetting::DisabledByManifest) => Permission::OffByManifest,
        Ok(other) => Permission::Unknown(other.0),
        Err(error) => Permission::Unknown(error.code().0),
    }
}

#[cfg(test)]
mod tests;
