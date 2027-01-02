//! The window: connects the form, the tabs, the host key questions and the load
//! test.

mod agents;
mod alerts;
mod calm;
mod clipboard;
mod closing;
mod connect;
mod connections;
mod consent;
mod find;
mod full_screen;
mod hiding;
mod keys;
mod listen;
mod logged_in;
mod logins;
mod measure;
mod pictures;
mod questions;
mod quick;
mod quick_line;
mod render;
mod replace_key;
mod restore;
mod sessions;
mod shells;
mod sizes;
mod stage;
mod tmux;

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, ScrollHandle, SharedString, Task, Window};
use mrx_term::GridSize;
use tokio::runtime::Handle;

use crate::connect_form::{Connect, ConnectForm, GivenUp};
use crate::double_click::Guarded;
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
use alerts::Telling;
use calm::Calm;
use closing::Closing;
pub use connect::ConnectProblem;
pub use keys::{FindInTerminal, FullScreen, NextAgent, QuickConnection, ToggleSide, init};
use stage::Stage;

/// The size of a terminal before the window is laid out for the first time.
const FIRST_GRID: GridSize = GridSize {
    cols: 120,
    rows: 30,
};
const TICK: Duration = Duration::from_secs(1);

pub struct MainWindow {
    runtime: Handle,
    /// `input_order` protects this window.
    keys_in_order: bool,
    stage: Stage,
    closing: Closing,
    prompt: WindowPrompt,
    notices: Notices,
    /// The notice on the screen and its dialog.
    dialog: Option<(u64, Guarded)>,
    logins: Logins,
    /// The question of a login on the screen and its dialog.
    login_dialog: Option<(u64, Opened)>,
    /// The tab that asks before its client of tmux starts, its attempt and the dialog.
    consent: Option<(u64, u64, Guarded)>,
    /// The same for the list of the sessions.
    choice: Option<(u64, u64, Guarded)>,
    /// The active tab gets the keyboard when that dialog has gone.
    focus_waits: bool,
    form: Entity<ConnectForm>,
    /// The form is there although there are tabs.
    quick_line: bool,
    /// What is wrong with the address in it.
    address_problem: Option<SharedString>,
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
    telling: Telling,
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
        let (load_test, system) = (start.load_test, start.system.clone());
        Self::begin_alerts(&system, window, cx);
        let form = cx.new(|cx| ConnectForm::new(load_test, window, cx));
        cx.subscribe_in(&form, window, |main, _, connect: &Connect, window, cx| {
            main.quick_connect(connect, window, cx);
        })
        .detach();
        cx.subscribe_in(&form, window, |main, _, _: &GivenUp, window, cx| {
            main.give_up_quick_line(window, cx);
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
        cx.observe_window_activation(window, |main, window, cx| {
            main.watch_tabs(window, cx);
        })
        .detach();

        let (prompt, of_keys) = WindowPrompt::new();
        let (logins, of_logins) = Logins::new();
        let questions = [
            questions::listen(of_keys, Self::ask, window, cx),
            questions::listen(of_logins, Self::ask_login, window, cx),
        ];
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
            choice: None,
            focus_waits: false,
            form,
            quick_line: false,
            address_problem: None,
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
            telling: Telling::new(system),
            _questions: questions,
            _ticks: Self::ticks(cx),
            load_test,
        }
    }
}

#[cfg(test)]
mod tests;
