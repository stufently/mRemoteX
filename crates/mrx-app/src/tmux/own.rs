//! A connection only for the list of the sessions, when the tabs have no room for a command. It
//! asks nobody anything: without an answer that is known already it just fails.

use std::rc::Rc;

use gpui_kit::Task;
use mrx_ssh::{
    HostKeyPrompt, HostKeyQuestion, LoginPrompt, LoginQuestion, Refused, SessionEvent, SessionSink,
};
use secrecy::SecretString;
use tokio::sync::{mpsc, oneshot};

use crate::logins::Verdict;
use crate::terminal_view::Remote;

/// Trusts no key and types no answer.
#[derive(Clone)]
pub struct Silent {
    pub events: mpsc::UnboundedSender<SessionEvent>,
    pub verdict: Verdict,
}

impl LoginPrompt for Silent {
    fn ask(&self, _: LoginQuestion) -> oneshot::Receiver<Option<Vec<SecretString>>> {
        // Without a sender, which cancels the login.
        oneshot::channel().1
    }

    fn refused(&self, what: Refused<'_>) {
        if what == (Refused::Password { saved: true }) {
            self.verdict.refused();
        }
    }

    fn may_send_saved(&self) -> bool {
        self.verdict.may_send_saved()
    }
}

impl HostKeyPrompt for Silent {
    fn ask(&self, _: HostKeyQuestion) -> oneshot::Receiver<bool> {
        oneshot::channel().1
    }
}

impl SessionSink for Silent {
    fn on_output(&mut self, _: &[u8]) -> Vec<u8> {
        Vec::new()
    }

    fn on_event(&mut self, event: SessionEvent) {
        let _ = self.events.send(event);
    }
}

pub struct OwnLine {
    /// No other one of this program has it.
    pub number: u64,
    pub remote: Rc<dyn Remote>,
    /// Passes its events to the window.
    pub _events: Task<()>,
}

impl Drop for OwnLine {
    /// Dropping the handle alone would leave the connection open.
    fn drop(&mut self) {
        self.remote.close();
    }
}

#[cfg(test)]
mod tests {
    use mrx_core::{Command, Document, LoginChange, SecretKind};
    use mrx_ssh::HostId;

    use super::*;
    use crate::logins::Refusals;

    /// Whoever drops the sender says "no" to a key and cancels a login.
    #[tokio::test]
    async fn nothing_is_answered_or_trusted() {
        let silent = Silent {
            events: mpsc::unbounded_channel().0,
            verdict: Verdict::default(),
        };
        let host = HostId::new("web-01", 22);
        let question = HostKeyQuestion {
            host: host.clone(),
            algorithm: "ssh-ed25519".into(),
            fingerprint: "SHA256:unknown".into(),
        };
        assert!(HostKeyPrompt::ask(&silent, question).await.is_err());
        let question = LoginQuestion::Password {
            host,
            user: "admin".into(),
            retry: true,
        };
        assert!(LoginPrompt::ask(&silent, question).await.is_err());
    }

    /// Nobody sees this login, so what the server says to the saved password must not be lost.
    #[test]
    fn only_a_refused_saved_password_is_noted() {
        for (what, is_noted) in [
            (Refused::Password { saved: true }, true),
            (Refused::Password { saved: false }, false),
            (Refused::Passphrase("key".as_ref()), false),
        ] {
            let mut document = Document::default();
            let mut run = |command| document.apply(command, LoginChange::Allow).unwrap();
            let add = Command::AddServer {
                parent: None,
                name: "web-01".into(),
                host: "web-01".into(),
            };
            let id = run(add).unwrap();
            run(Command::SetSecret {
                id,
                kind: SecretKind::Password,
                value: Some("s3cret".into()),
            });
            let silent = Silent {
                events: mpsc::unbounded_channel().0,
                verdict: Refusals::default().verdict_for(id, &document),
            };
            assert!(silent.may_send_saved(), "{what:?}");
            silent.refused(what);
            assert_eq!(silent.may_send_saved(), !is_noted, "{what:?}");
        }
    }
}
