//! The window: connects the form, the tabs, the host key questions and the load
//! test.

mod known_keys;
mod measure;
mod questions;
mod render;
mod replace_key;
mod sessions;
mod sizes;

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::component::dialog::DialogId;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, KeyBinding, ScrollHandle, SharedString, Task, Window, actions,
};
use mrx_term::GridSize;
use tokio::runtime::Handle;

use crate::connect_form::{Connect, ConnectForm};
use crate::host_keys::{Notices, WindowPrompt};
use crate::load_test::Flood;
use crate::memory::{MemoryUsage, memory_usage};
use crate::session_tab::SessionTab;
use crate::start::Data;
use crate::tabs::TabList;
use known_keys::KnownKeys;

/// The size of a terminal before the window is laid out for the first time.
const FIRST_GRID: GridSize = GridSize {
    cols: 120,
    rows: 30,
};
const TICK: Duration = Duration::from_secs(1);

actions!(mremotex, [NextTab, PreviousTab]);

/// Call it once, after `gpui_kit::init`.
pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, None),
    ]);
}

pub struct MainWindow {
    runtime: Handle,
    /// `input_order` protects this window.
    keys_in_order: bool,
    keys: KnownKeys,
    prompt: Arc<WindowPrompt>,
    notices: Notices,
    /// The notice on the screen and its dialog.
    dialog: Option<(u64, DialogId)>,
    form: Entity<ConnectForm>,
    /// Why the last command was not carried out.
    problem: Option<SharedString>,
    tabs: TabList<SessionTab>,
    last_tab: u64,
    tab_scroll: ScrollHandle,
    /// The size of the visible terminal, and soon of all others. Without tabs, the
    /// size that the first one is going to have.
    grid: GridSize,
    memory: std::io::Result<MemoryUsage>,
    flood: Option<Flood>,
    resizing: Option<Task<()>>,
    question_watch: Option<Task<()>>,
    _loading: Option<Task<()>>,
    _questions: Task<()>,
    _ticks: Task<()>,
}

impl MainWindow {
    /// Does not wait for data that is still being read.
    pub fn new(
        runtime: Handle,
        keys_in_order: bool,
        data: Data,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (keys, loading) = match data {
            Data::Opened(keys) => (keys.into(), None),
            Data::Opening(mut opening) => {
                let loading = KnownKeys::Loading(opening.folder.clone());
                let task = cx.spawn(async move |main, cx| {
                    let keys = opening.keys().await;
                    let _ = main.update(cx, |main, cx| {
                        main.keys = keys.into();
                        cx.notify();
                    });
                });
                (loading, Some(task))
            }
        };
        let form = cx.new(|cx| ConnectForm::new(window, cx));
        form.update(cx, |form, cx| form.focus(window, cx));
        cx.subscribe_in(&form, window, |main, _, connect: &Connect, window, cx| {
            main.connect(connect, window, cx);
        })
        .detach();
        // Closing the window drops the tabs, which ends their sessions. This is
        // for a program that quits with the window open.
        cx.on_app_quit(|main, _| {
            main.tabs.clear();
            async {}
        })
        .detach();

        let (prompt, mut asked) = WindowPrompt::new();
        let questions = cx.spawn_in(window, async move |main, cx| {
            while let Some(asked) = asked.recv().await {
                let shown = main.update_in(cx, |main, window, cx| main.ask(asked, window, cx));
                if shown.is_err() {
                    break;
                }
            }
        });
        let ticks = cx.spawn_in(window, async move |main, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if main.update(cx, |main, cx| main.tick(cx)).is_err() {
                    break;
                }
            }
        });
        Self {
            runtime,
            keys_in_order,
            keys,
            prompt: Arc::new(prompt),
            notices: Notices::default(),
            dialog: None,
            form,
            problem: None,
            tabs: TabList::default(),
            last_tab: 0,
            tab_scroll: ScrollHandle::new(),
            grid: FIRST_GRID,
            memory: memory_usage(),
            flood: None,
            resizing: None,
            question_watch: None,
            _loading: loading,
            _questions: questions,
            _ticks: ticks,
        }
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        self.memory = memory_usage();
        if let (Some(flood), Ok(memory)) = (&mut self.flood, &self.memory) {
            flood.tick(memory.private_bytes, Instant::now());
        }
        for tab in self.tabs.iter_mut() {
            tab.update_title();
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
