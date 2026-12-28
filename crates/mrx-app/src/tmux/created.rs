//! What the server says about the creation of a session.

use gpui_kit::App;
use mrx_core::{NodeId, SavedSession, SavedTab};
use mrx_ssh::{ExecError, ExecOutput};
use mrx_tmux::Mark;
use mrx_tmux::create::{self, CreateProblem, Created};

use super::creating::Step;
use super::losing::Losing;
use crate::session_tab::SessionTab;
use crate::strings;

impl SessionTab {
    /// Gives the server and the folder if the session is there. Then the tab is one of a session
    /// like all others, and has to look for it.
    pub fn on_created(
        &mut self,
        mark: &Mark,
        answer: Result<ExecOutput, ExecError>,
        cx: &mut App,
    ) -> Option<(NodeId, String)> {
        if !matches!(self.step(), Some(Step::Sent)) {
            return None;
        }
        let answer = match answer {
            Ok(output) => create::read(mark, &output.stdout, &output.stderr),
            Err(ExecError::NoChannel) => {
                self.creating()?.failed(None, Step::Refused(false));
                self.stop(strings::NO_CREATION, cx);
                return None;
            }
            Err(ExecError::Timeout | ExecError::TooLong | ExecError::Lost) => {
                Err(CreateProblem::Unknown)
            }
        };
        match answer {
            Ok(created) => self.has_created(created),
            Err(CreateProblem::Unknown) => {
                self.stop(strings::CREATION_UNKNOWN, cx);
                None
            }
            Err(problem) => {
                self.creating()?.failed(Some(problem), Step::Refused(true));
                None
            }
        }
    }

    fn has_created(&mut self, created: Created) -> Option<(NodeId, String)> {
        let SavedTab::Server(server) = self.origin.saved else {
            return None;
        };
        let account = self.account.clone()?;
        let tmux = self.tmux.as_mut()?;
        let creating = tmux.creating.take()?;
        (tmux.incomplete, tmux.is_new) = (created.incomplete, true);
        if creating.is_warned {
            tmux.agreed = Losing::exits();
        }
        let key = created.key;
        let session = SavedSession {
            pid: key.server_pid,
            start: key.server_start,
            id: key.id,
            created: key.created,
            name: creating.filled.name,
            host: account.host,
            port: account.port,
            user: account.user,
        };
        self.origin.saved = SavedTab::Tmux { server, session };
        Some((server, creating.filled.folder))
    }
}
