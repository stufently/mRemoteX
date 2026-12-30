//! The taskbar and the notification center. Nothing here may disturb the window or the terminals,
//! so an error ends here.

mod buttons;
mod number;
mod registry;

use std::cell::RefCell;

use gpui_kit::{App, Task, Window};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use windows::UI::Notifications::ToastNotificationManager;
use windows::core::HSTRING;

use super::{APP_ID, System};
use crate::clipboard;
use buttons::Hooks;

pub struct Windows {
    new_buttons: RefCell<Option<UnboundedReceiver<()>>>,
    _hooks: Hooks,
}

impl Windows {
    /// Call it once, before the first window opens.
    pub fn new() -> Self {
        let (events, new_buttons) = unbounded_channel();
        Self {
            new_buttons: RefCell::new(Some(new_buttons)),
            _hooks: buttons::watch(events),
        }
    }
}

impl System for Windows {
    fn register(&self) {
        let _ = registry::set_activator(APP_ID, registry::ACTIVATOR);
    }

    fn flash(&self, window: &Window) {
        window.request_attention();
    }

    fn show_number(&self, count: usize, window: &Window, cx: &App) {
        let Some(handle) = clipboard::windows::handle(window) else {
            return;
        };
        let scale = window.scale_factor();
        // Not here: the taskbar is another process, and while this thread waits for it, the window
        // gets messages. In an update of GPUI they would be lost.
        cx.spawn(async move |_| {
            let _ = number::show(handle, count, scale);
        })
        .detach();
    }

    fn new_buttons(&self) -> Option<UnboundedReceiver<()>> {
        self.new_buttons.take()
    }

    fn clear(&self, cx: &App) -> Task<()> {
        cx.background_executor().spawn(async {
            let history = ToastNotificationManager::History();
            let _ = history.and_then(|history| history.ClearWithId(&HSTRING::from(APP_ID)));
        })
    }
}
