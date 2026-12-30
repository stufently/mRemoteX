//! A tab goes with its session: another name, and another session in the same client.

use mrx_core::SavedTab;
use mrx_tmux::poll::Found;

use super::losing::Losing;
use crate::session_tab::SessionTab;
use crate::visible::visible_text;

impl SessionTab {
    /// The answer to a poll that was not for this tab. A key of tmux can bring another session
    /// into its client, and then the tab is about that one. `true`: something has changed.
    pub fn follow(&mut self, found: &Found) -> bool {
        let Some(old) = self.session_key() else {
            return false;
        };
        let pid = self.client_pid().filter(|_| self.is_connected());
        let mut clients = found.clients.iter().flatten();
        let shown = clients.find(|client| Some(client.pid) == pid);
        let now = found.sessions.iter().find(|session| {
            let key = &session.key;
            let is_same_tmux =
                (key.server_pid, key.server_start) == (old.server_pid, old.server_start);
            match shown {
                // A number means something only to its own tmux.
                Some(client) => is_same_tmux && key.id == client.session,
                // Nobody knows what the client shows. Only the name can be new.
                None => *key == old,
            }
        });
        now.is_some_and(|now| {
            let is_other = now.key != old;
            if is_other
                && let SavedTab::Tmux { session, .. } = &mut self.origin.saved
                && let Some(tmux) = &mut self.tmux
            {
                (session.id, session.created) = (now.key.id, now.key.created);
                // The user has agreed to what the settings do to the other one.
                tmux.agreed = Losing::default();
            }
            self.rename(&now.name) || is_other
        })
    }

    /// The name counts only for the screen. Anybody on the server can change it.
    pub(super) fn rename(&mut self, name: &str) -> bool {
        let SavedTab::Tmux { session, .. } = &mut self.origin.saved else {
            return false;
        };
        let is_other = session.name != name;
        if is_other {
            name.clone_into(&mut session.name);
            self.origin.name = visible_text(name);
            self.update_title();
        }
        is_other
    }
}
