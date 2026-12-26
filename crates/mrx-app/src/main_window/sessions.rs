//! The tabs: opening and closing them, and which one is shown.

use std::sync::Arc;
use std::time::Instant;

use gpui_kit::{Context, Focusable as _, Window};
use mrx_ssh::{ConnectRequest, HostKeyStore, PtySize, SessionEvent};

use super::{MainWindow, NextTab, PreviousTab};
use crate::connect_form::{Connect, parse_form};
use crate::session_tab::SessionTab;
use crate::terminal_view::GridChanged;
use crate::{settings, strings};

impl MainWindow {
    pub(super) fn connect(
        &mut self,
        connect: &Connect,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.notify();
        // The window shows the reason all the time. The form stays as it is.
        let Some(keys) = self.stage.keys() else {
            return;
        };
        let keys = keys.clone();
        let size = PtySize {
            cols: self.grid.cols,
            rows: self.grid.rows,
        };
        for _ in 0..connect.count {
            match parse_form(&connect.input, size, settings::connect_limit(cx)) {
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
    pub(super) fn on_session_event(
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
            Some(event) => tab.on_event(event),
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

    pub(super) fn close_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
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
    pub(super) fn select_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.activate(index);
        self.show_active(window, cx);
    }

    pub(super) fn next_tab(&mut self, _: &NextTab, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.next();
        self.show_active(window, cx);
        self.scroll_to_active_tab();
    }

    pub(super) fn previous_tab(
        &mut self,
        _: &PreviousTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tabs.prev();
        self.show_active(window, cx);
        self.scroll_to_active_tab();
    }

    /// Only the active terminal draws. It gets the keyboard, or the form does.
    pub(super) fn show_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
}
