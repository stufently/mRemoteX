//! Sends a pasted picture over the connection of its tab and types the path, but only where the
//! picture was pasted.

mod place;

use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Entity, Window};
use mrx_core::SavedTab;

use self::place::{Look, Place, Reader, Saved};
use super::MainWindow;
use crate::picture::{Problem, Said};
use crate::session_tab::SessionTab;
use crate::terminal_view::{Pictured, TerminalView};
use crate::{readable, strings};

impl MainWindow {
    pub(super) fn follow_pictures(
        &self,
        tab: &SessionTab,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let id = tab.id;
        let pasted = move |main: &mut Self,
                           _: &Entity<TerminalView>,
                           pasted: &Pictured,
                           window: &mut Window,
                           cx: &mut Context<Self>| {
            main.picture_pasted(id, pasted, window, cx);
        };
        cx.subscribe_in(&tab.view, window, pasted).detach();
    }

    fn picture_pasted(
        &mut self,
        id: u64,
        pasted: &Pictured,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.iter().find(|tab| tab.id == id) else {
            return;
        };
        if pasted.by_ctrl_v && !self.is_for_agent(tab, cx) {
            return tab.view.update(cx, |view, cx| view.send_ctrl_v(cx));
        }
        let Some(reader) = reader(tab) else {
            return;
        };
        if tab.picture.is_sending() {
            struct StillSending;
            let notice = readable::info(strings::STILL_SENDING_PICTURE).id::<StillSending>();
            return window.push_notification(notice, cx);
        }
        let place = Place {
            tab: id,
            attempt: tab.attempt,
            session: tab.session_key(),
            reader,
            view: tab.view.clone(),
            keys: tab.view.read(cx).keys_sent(),
        };
        // Now, and not when the picture is ready: a person can go on at once.
        let look = match &place.reader {
            Reader::Tmux(remote, Some(client)) => Some((Look::begin(remote), *client)),
            _ => None,
        };
        let image = pasted.image.clone();
        let task = cx.spawn_in(window, async move |main, cx| {
            let saved = place.send(image, look, cx).await;
            let _ = main.update_in(cx, |main, window, cx| {
                main.picture_is_there(&place, saved, window, cx);
            });
        });
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.picture.say(Some(Said::Sending));
            tab.picture.task = Some(task);
        }
        cx.notify();
    }

    /// Whether Ctrl+V asks an agent on a server for a picture. One on this computer reads the
    /// clipboard itself.
    fn is_for_agent(&self, tab: &SessionTab, cx: &Context<Self>) -> bool {
        let is_in_front = || {
            let agents = self.stage.agents();
            agents.is_some_and(|agents| agents.read(cx).is_in_front(tab.id, cx))
        };
        !tab.is_local() && (is_in_front() || tab.tmux.is_none() && tab.view.read(cx).is_line())
    }

    fn picture_is_there(
        &mut self,
        place: &Place,
        saved: Result<Saved, Problem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == place.tab) else {
            return;
        };
        cx.notify();
        let Saved { path, is_same } = match saved {
            Ok(saved) => saved,
            Err(problem) => return tab.picture.say(Some(Said::Failed(problem))),
        };
        let is_same = is_same
            && tab.is_connected()
            && tab.attempt == place.attempt
            && tab.session_key() == place.session;
        if is_same {
            tab.picture.say(None);
            place
                .view
                .update(cx, |view, cx| view.paste_text(path, window, cx));
        } else {
            tab.picture.say(Some(Said::Waits(path)));
        }
    }

    /// A person wants the path where the tab is now.
    pub(super) fn insert_picture(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.tabs.iter_mut().find(|tab| tab.id == id);
        let Some(tab) = tab.filter(|tab| tab.is_connected()) else {
            return;
        };
        if let Some(Said::Waits(path)) = tab.picture.said.take() {
            let view = tab.view.clone();
            view.update(cx, |view, cx| view.paste_text(path, window, cx));
        }
        self.focus_active(window, cx);
        cx.notify();
    }

    pub(super) fn forget_picture(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.picture.say(None);
        }
        self.focus_active(window, cx);
        cx.notify();
    }
}

/// None: there is no connection.
fn reader(tab: &SessionTab) -> Option<Reader> {
    let remote = tab.remote().filter(|_| tab.is_connected())?.clone();
    Some(match &tab.origin.saved {
        SavedTab::Local(shell) if shell.starts_with("wsl:") => Reader::Wsl,
        SavedTab::Local(_) => Reader::Windows,
        _ if tab.tmux.is_some() => Reader::Tmux(remote, tab.client_pid()),
        _ => Reader::Server(remote),
    })
}
