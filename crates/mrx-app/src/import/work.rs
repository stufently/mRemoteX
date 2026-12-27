//! Waiting for another thread without stopping the window.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui_kit::{Context, Task, Window};
use tokio::sync::oneshot;

use super::ImportWindow;
use super::state::Busy;

/// Something on another thread. Without this nobody waits for its result, and a long work ends
/// soon.
pub(super) struct Work {
    pub(super) stop: Stop,
    _tasks: Vec<Task<()>>,
}

#[derive(Default)]
pub(super) struct Stop(Arc<AtomicBool>);

impl Stop {
    pub(super) fn now(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// For the thread.
    pub(super) fn is_wanted(&self) -> impl Fn() -> bool + Send + Sync + use<> {
        let stopped = self.0.clone();
        move || stopped.load(Ordering::Relaxed)
    }
}

impl Drop for Stop {
    fn drop(&mut self) {
        self.now();
    }
}

impl Work {
    pub(super) fn new(stop: Stop, tasks: Vec<Task<()>>) -> Self {
        Self {
            stop,
            _tasks: tasks,
        }
    }
}

impl ImportWindow {
    /// `then` gets the result, unless the work was given up. None: the thread has died.
    pub(super) fn wait_for<T: 'static>(
        &self,
        result: oneshot::Receiver<T>,
        then: impl FnOnce(&mut Self, Option<T>, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        cx.spawn_in(window, async move |this, cx| {
            let result = result.await.ok();
            let _ = this.update_in(cx, |this, window, cx| {
                this.busy = None;
                then(this, result, window, cx);
                cx.notify();
            });
        })
    }

    pub(super) fn begin(&mut self, busy: Busy, task: Task<()>, cx: &mut Context<Self>) {
        self.busy = Some(busy);
        self.work = Some(Work::new(Stop::default(), vec![task]));
        cx.notify();
    }
}
