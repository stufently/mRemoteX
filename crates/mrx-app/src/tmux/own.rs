//! A connection only for the list of the sessions, when the tabs have no room for a command. It
//! asks nobody anything: without an answer that is known already it just fails.

use std::rc::Rc;

use gpui_kit::Task;
use mrx_ssh::{
    HostKeyPrompt, HostKeyQuestion, LoginPrompt, LoginQuestion, Refused, SessionEvent, SessionSink,
};
use secrecy::SecretString;
use tokio::sync::{mpsc, oneshot};

use crate::terminal_view::Remote;

pub enum OwnEvent {
    /// The server did not take the saved password.
    Refused,
    Session(SessionEvent),
}

/// Trusts no key and types no answer. All it says comes in order over the one channel.
#[derive(Clone)]
pub struct Silent(pub mpsc::UnboundedSender<OwnEvent>);

impl LoginPrompt for Silent {
    fn ask(&self, _: LoginQuestion) -> oneshot::Receiver<Option<Vec<SecretString>>> {
        // Without a sender, which cancels the login.
        oneshot::channel().1
    }

    fn refused(&self, what: Refused<'_>) {
        if what == Refused::Password {
            let _ = self.0.send(OwnEvent::Refused);
        }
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
        let _ = self.0.send(OwnEvent::Session(event));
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
    use mrx_ssh::HostId;

    use super::*;

    /// Whoever drops the sender says "no" to a key and cancels a login.
    #[tokio::test]
    async fn nothing_is_answered_or_trusted() {
        let (events, mut said) = mpsc::unbounded_channel();
        let silent = Silent(events);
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
        silent.refused(Refused::Passphrase("key".as_ref()));
        assert!(said.try_recv().is_err(), "a key file is no saved password");
        silent.refused(Refused::Password);
        assert!(matches!(said.try_recv(), Ok(OwnEvent::Refused)));
    }
}
