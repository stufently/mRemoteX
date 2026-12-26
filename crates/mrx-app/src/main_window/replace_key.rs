//! "Replace server key…" in the menu of a tab. It never connects on its own.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::{Context, Window};
use mrx_ssh::{HostId, HostKeyError, HostKeyStore, Timeouts};

use super::MainWindow;
use crate::host_keys::Notice;
use crate::strings;

impl MainWindow {
    /// Shows the question, if the server of this tab has shown another key.
    pub(super) fn ask_to_replace(&mut self, tab: u64, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.tabs.iter().find(|other| other.id == tab);
        let Some((host, (old, new))) =
            tab.and_then(|tab| Some((tab.origin.host.clone()?, tab.changed_key.clone()?)))
        else {
            return;
        };
        self.notices.replace(host, old, new);
        self.show_questions(window, cx);
    }

    /// The user has answered the notice on the screen.
    pub(super) fn answered(
        &mut self,
        id: u64,
        agreed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((_, dialog)) = self.dialog.take_if(|(shown, _)| *shown == id) {
            window.close_dialog_by_id(dialog, cx);
        }
        let notice = self.notices.resolve(id, agreed);
        if agreed && let Some(Notice::Replace { host, old, new }) = notice {
            self.replace_key(host, old, new, window, cx);
        }
        self.show_questions(window, cx);
    }

    fn replace_key(
        &self,
        host: HostId,
        old: String,
        new: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(keys) = self.stage.keys() else {
            return;
        };
        let (id, old_key) = (host.clone(), old.clone());
        let replace = move |keys: &HostKeyStore| keys.replace(&id, &old_key, &new);
        let limit = Timeouts::default().save;
        let replacing = self.runtime.spawn(keys.clone().in_turn(limit, replace));
        cx.spawn_in(window, async move |main, cx| {
            let result = replacing.await.unwrap_or(Err(HostKeyError::Internal));
            let _ = main.update_in(cx, |main, window, cx| {
                main.on_replaced(&host, &old, result, window, cx);
            });
        })
        .detach();
    }

    /// After a login. The key that was refused before can be the one of somebody in between.
    pub(super) fn key_is_trusted(&mut self, host: &HostId) {
        let tabs = self.tabs.iter_mut();
        for tab in tabs.filter(|tab| tab.origin.host.as_ref() == Some(host)) {
            tab.changed_key = None;
        }
        self.notices.drop_replace(host);
    }

    fn on_replaced(
        &mut self,
        host: &HostId,
        old: &str,
        result: Result<(), HostKeyError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(()) => {
                for tab in self.tabs.iter_mut() {
                    if tab.origin.host.as_ref() != Some(host) {
                        continue;
                    }
                    // Another tab can know of a later change.
                    tab.changed_key.take_if(|(trusted, _)| trusted == old);
                }
                self.problem = None;
                let text = strings::key_replaced(host);
                window.push_notification(Notification::success(text), cx);
            }
            Err(error) => {
                self.problem = Some(strings::key_not_replaced(host, &error).into());
            }
        }
        cx.notify();
    }
}
