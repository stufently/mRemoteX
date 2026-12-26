//! From a session, on a thread of its own, to the window.

use gpui_kit::{Context, Task, Window};
use tokio::sync::mpsc;

use super::MainWindow;

/// Passes what a session says to the window, and None when nothing more comes.
pub(super) fn listen<E: 'static>(
    mut events: mpsc::UnboundedReceiver<E>,
    id: u64,
    tell: fn(&mut MainWindow, u64, Option<E>, &mut Window, &mut Context<MainWindow>),
    window: &Window,
    cx: &Context<MainWindow>,
) -> Task<()> {
    cx.spawn_in(window, async move |main, cx| {
        loop {
            let event = events.recv().await;
            let is_last = event.is_none();
            let update = main.update_in(cx, |main, window, cx| tell(main, id, event, window, cx));
            if is_last || update.is_err() {
                return;
            }
        }
    })
}
