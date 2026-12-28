//! The window: connects the form, the tabs, the host key questions and the load
//! test.

mod calm;
mod closing;
mod connect;
mod connections;
mod consent;
mod listen;
mod logged_in;
mod logins;
mod measure;
mod questions;
mod quick;
mod render;
mod replace_key;
mod restore;
mod sessions;
mod shells;
mod sizes;
mod stage;
mod tmux;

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
use crate::local_shells::{Found, LocalShells};
use crate::login_dialog::Opened;
use crate::logins::Logins;
use crate::memory::{MemoryUsage, memory_usage};
use crate::session_tab::SessionTab;
use crate::settings;
use crate::start::Start;
use crate::tabs::TabList;
use calm::Calm;
use closing::Closing;
pub use connect::ConnectProblem;
use stage::Stage;

/// The size of a terminal before the window is laid out for the first time.
const FIRST_GRID: GridSize = GridSize {
    cols: 120,
    rows: 30,
};
const TICK: Duration = Duration::from_secs(1);

actions!(mremotex, [NextTab, PreviousTab]);

/// Call it once, after `gpui_kit::init`.
pub fn init(cx: &mut App) {
    settings::init(cx);
    cx.bind_keys([
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, None),
    ]);
}

pub struct MainWindow {
    runtime: Handle,
    /// `input_order` protects this window.
    keys_in_order: bool,
    stage: Stage,
    closing: Closing,
    prompt: WindowPrompt,
    notices: Notices,
    /// The notice on the screen and its dialog.
    dialog: Option<(u64, DialogId)>,
    logins: Logins,
    /// The question of a login on the screen and its dialog.
    login_dialog: Option<(u64, Opened)>,
    /// The tab that asks before its client of tmux starts, its attempt and the dialog.
    consent: Option<(u64, u64, DialogId)>,
    /// The active tab gets the keyboard when that dialog has gone.
    focus_waits: bool,
    form: Entity<ConnectForm>,
    /// Why the last command was not carried out.
    problem: Option<SharedString>,
    tabs: TabList<SessionTab>,
    last_tab: u64,
    shells: Entity<LocalShells>,
    tab_scroll: ScrollHandle,
    /// The size of the visible terminal, and soon of all others. Without tabs, the
    /// size that the first one is going to have.
    grid: GridSize,
    memory: std::io::Result<MemoryUsage>,
    flood: Option<Flood>,
    resizing: Option<Task<()>>,
    question_watch: Option<Task<()>>,
    calm: Calm,
    _questions: [Task<()>; 2],
    _ticks: Task<()>,
    /// Shows the buttons for testers.
    load_test: bool,
}

impl MainWindow {
    /// Does not wait for data that is still being read.
    pub fn new(
        runtime: Handle,
        keys_in_order: bool,
        mut start: Start,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        start.begin_settings(cx);
        settings::follow(window, cx);
        let load_test = start.load_test;
        let form = cx.new(|cx| ConnectForm::new(load_test, window, cx));
        cx.subscribe_in(&form, window, |main, _, connect: &Connect, window, cx| {
            main.quick_connect(connect, window, cx);
        })
        .detach();
        let main = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            let may_close = main.update(cx, |main, cx| main.may_close(window, cx));
            may_close.unwrap_or(true)
        });
        // Closing the window drops the tabs, which ends their sessions. This is
        // for a program that quits with the window open, such as at the end of Windows.
        cx.on_app_quit(|main, cx| {
            main.tabs.clear();
            main.clear_password(cx);
            main.save_a_last_time(cx);
            async {}
        })
        .detach();
        let shells = cx.new(|cx| LocalShells::new(start.find_shells.clone(), cx));
        cx.subscribe_in(&shells, window, |main, _, _: &Found, window, cx| {
            main.shells_found(window, cx);
        })
        .detach();
        let stage = Stage::start(start, window, cx);

        let (prompt, of_keys) = WindowPrompt::new();
        let (logins, of_logins) = Logins::new();
        let questions = [
            questions::listen(of_keys, Self::ask, window, cx),
            questions::listen(of_logins, Self::ask_login, window, cx),
        ];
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
            stage,
            closing: Closing::default(),
            prompt,
            notices: Notices::default(),
            dialog: None,
            logins,
            login_dialog: None,
            consent: None,
            focus_waits: false,
            form,
            problem: None,
            tabs: TabList::default(),
            last_tab: 0,
            shells,
            tab_scroll: ScrollHandle::new(),
            grid: FIRST_GRID,
            memory: memory_usage(),
            flood: None,
            resizing: None,
            question_watch: None,
            calm: Calm::default(),
            _questions: questions,
            _ticks: ticks,
            load_test,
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
