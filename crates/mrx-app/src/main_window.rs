//! The window: connects the form, the tabs, the host key questions and the load
//! test.

mod known_keys;
mod measure;
mod render;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, Focusable as _, KeyBinding, ScrollHandle, SharedString, Task, Window,
    actions, px,
};
use mrx_ssh::{ConnectRequest, HostKeyStore, PtySize, SessionEvent};
use mrx_term::GridSize;
use tokio::runtime::Handle;

use crate::connect_form::{Connect, ConnectForm, parse_form};
use crate::host_keys::{self, Asked, Notices, WindowPrompt};
use crate::load_test::Flood;
use crate::memory::{MemoryUsage, memory_usage};
use crate::session_tab::SessionTab;
use crate::strings;
use crate::tabs::TabList;
use crate::terminal_view::GridChanged;
use known_keys::KnownKeys;

/// The size of a terminal before the window is laid out for the first time.
const FIRST_GRID: GridSize = GridSize {
    cols: 120,
    rows: 30,
};
/// How long the size must stay the same before the hidden terminals follow. Each
/// of them has to wrap its whole scrollback again.
const RESIZE_DELAY: Duration = Duration::from_millis(150);
/// Lets the window answer between two terminals.
const RESIZE_PAUSE: Duration = Duration::from_millis(1);
const TICK: Duration = Duration::from_secs(1);
/// How often to look whether a session still waits for the answer to a question.
const QUESTION_TICK: Duration = Duration::from_millis(200);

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
    known_hosts: PathBuf,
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
    /// Starts to read the file with the known keys and does not wait for it.
    pub fn new(
        runtime: Handle,
        keys_in_order: bool,
        known_hosts: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let loading = known_hosts.clone().map(|path| {
            let keys = KnownKeys::load(runtime.clone(), path);
            cx.spawn(async move |main, cx| {
                let keys = keys.await;
                let _ = main.update(cx, |main, cx| {
                    main.keys = keys;
                    cx.notify();
                });
            })
        });
        let keys = match loading {
            Some(_) => KnownKeys::Loading,
            None => KnownKeys::Unusable(strings::NO_DATA_DIR.into()),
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
            known_hosts: known_hosts.unwrap_or_default(),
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

    fn connect(&mut self, connect: &Connect, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        // The window shows the reason all the time. The form stays as it is.
        let KnownKeys::Ready(keys) = &self.keys else {
            return;
        };
        let keys = keys.clone();
        let size = PtySize {
            cols: self.grid.cols,
            rows: self.grid.rows,
        };
        for _ in 0..connect.count {
            match parse_form(&connect.input, size) {
                Ok(request) => self.open_tab(request, keys.clone(), window, cx),
                Err(error) => {
                    self.problem = Some(strings::form_error(error).into());
                    return;
                }
            }
        }
        self.problem = None;
        self.form
            .update(cx, |form, cx| form.clear_secret(window, cx));
        self.show_active(window, cx);
        self.scroll_to_active_tab();
    }

    fn open_tab(
        &mut self,
        request: ConnectRequest,
        keys: Arc<HostKeyStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.last_tab += 1;
        let id = self.last_tab;
        let prompt = self.prompt.clone();
        let (mut tab, mut events) = SessionTab::open(id, request, &self.runtime, keys, prompt, cx);
        cx.subscribe(&tab.view, |main, _, GridChanged(size), cx| {
            main.grid_changed(*size, cx);
        })
        .detach();
        tab.events = Some(cx.spawn_in(window, async move |main, cx| {
            while let Some(event) = events.recv().await {
                let update = main.update_in(cx, |main, window, cx| {
                    main.on_session_event(id, Some(event), window, cx);
                });
                if update.is_err() {
                    return;
                }
            }
            let _ = main.update_in(cx, |main, window, cx| {
                main.on_session_event(id, None, window, cx);
            });
        }));
        self.tabs.push(tab);
    }

    /// `None` means that the session will not say anything more.
    fn on_session_event(
        &mut self,
        id: u64,
        event: Option<SessionEvent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let changed = match event {
            Some(event) => tab.on_event(event, &self.known_hosts),
            None => {
                tab.on_silence();
                None
            }
        };
        tab.update_title();
        if tab.is_over()
            && let Some(flood) = &mut self.flood
        {
            flood.tab_ended(id, Instant::now());
        }
        if let Some((old, new)) = changed {
            self.notices.changed(tab.host.clone(), old, new);
            self.show_notice(window, cx);
        }
        cx.notify();
    }

    fn close_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.close(index)
            && let Some(flood) = &mut self.flood
        {
            flood.tab_ended(tab.id, Instant::now());
        }
        self.show_active(window, cx);
        self.scroll_to_active_tab();
    }

    /// After a click on the tab. The bar itself brings that tab into view, together
    /// with a part of the next one.
    fn select_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.activate(index);
        self.show_active(window, cx);
    }

    fn next_tab(&mut self, _: &NextTab, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.next();
        self.show_active(window, cx);
        self.scroll_to_active_tab();
    }

    fn previous_tab(&mut self, _: &PreviousTab, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.prev();
        self.show_active(window, cx);
        self.scroll_to_active_tab();
    }

    /// The bar does this in its next layout.
    fn scroll_to_active_tab(&self) {
        if let Some(active) = self.tabs.active() {
            self.tab_scroll.scroll_to_item(active);
        }
    }

    /// Titles from the servers and the size of the window move the tabs. The active
    /// one stays in view, unless the user has scrolled it away.
    fn hold_active_tab(&self) {
        let bar = self.tab_scroll.bounds();
        let active = self.tabs.active();
        let tab = active.and_then(|active| self.tab_scroll.bounds_for_item(active));
        let Some(tab) = tab else {
            return;
        };
        let left = tab.left() + self.tab_scroll.offset().x;
        let right = left + tab.size.width;
        if left >= bar.left() - px(0.5) && right <= bar.right() + px(0.5) {
            self.scroll_to_active_tab();
        }
    }

    /// Only the active terminal draws. It gets the keyboard, or the form does.
    fn show_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let active = self.tabs.active();
        for (index, tab) in self.tabs.iter().enumerate() {
            let visible = active == Some(index);
            tab.view
                .update(cx, |view, cx| view.set_visible(visible, cx));
        }
        match self.tabs.active_tab() {
            Some(tab) => tab.view.focus_handle(cx).focus(window, cx),
            None => self.form.update(cx, |form, cx| form.focus(window, cx)),
        }
        cx.notify();
    }

    fn grid_changed(&mut self, grid: GridSize, cx: &mut Context<Self>) {
        self.grid = grid;
        self.resizing = Some(cx.spawn(async move |main, cx| {
            cx.background_executor().timer(RESIZE_DELAY).await;
            while let Ok(true) = main.update(cx, |main, cx| main.settle_one_tab(cx)) {
                cx.background_executor().timer(RESIZE_PAUSE).await;
            }
        }));
        cx.notify();
    }

    /// The window has another size and no tabs.
    fn future_grid_changed(&mut self, grid: GridSize, cx: &mut Context<Self>) {
        if self.tabs.len() == 0 && self.grid != grid {
            self.grid = grid;
            cx.notify();
        }
    }

    /// Brings one terminal to the size of the visible one. `false` if there is none
    /// left to do.
    fn settle_one_tab(&mut self, cx: &mut Context<Self>) -> bool {
        let grid = self.grid;
        self.tabs
            .iter()
            .any(|tab| tab.view.update(cx, |view, _| view.settle(grid)))
    }

    fn settle_tabs(&mut self, cx: &mut Context<Self>) {
        while self.settle_one_tab(cx) {}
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

    fn ask(&mut self, asked: Asked, window: &mut Window, cx: &mut Context<Self>) {
        self.notices.ask(asked);
        self.show_notice(window, cx);
        self.question_watch = Some(cx.spawn_in(window, async move |main, cx| {
            loop {
                cx.background_executor().timer(QUESTION_TICK).await;
                let waiting = main.update_in(cx, |main, window, cx| {
                    main.notices.drop_abandoned();
                    main.show_notice(window, cx);
                    main.notices.has_questions()
                });
                if !waiting.unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// Brings the dialog in line with the first notice.
    fn show_notice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let first = self.notices.first();
        if self.dialog.map(|(id, _)| id) == first.map(|(id, _)| id) {
            return;
        }
        if let Some((_, dialog)) = self.dialog.take() {
            window.close_dialog_by_id(dialog, cx);
        }
        if let Some((id, notice)) = first {
            let main = cx.weak_entity();
            let answer = move |trusted, window: &mut Window, cx: &mut App| {
                let _ = main.update(cx, |main, cx| {
                    main.notices.resolve(id, trusted);
                    main.show_notice(window, cx);
                });
            };
            let dialog = host_keys::open_dialog(notice, &self.known_hosts, window, cx, answer);
            self.dialog = Some((id, dialog));
        }
    }
}

#[cfg(test)]
mod tests;
