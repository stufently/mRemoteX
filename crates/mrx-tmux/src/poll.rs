//! Which sessions there are.

mod read;

use std::fmt;

use crate::{Mark, Script, SessionKey, Version};
pub(crate) use read::key;
pub use read::read;

/// A name is only for the screen, so it is cut: a server may have one of any length.
const MAX_NAME: usize = 256;

#[derive(Clone, PartialEq, Eq)]
pub struct Found {
    pub version: Version,
    /// The oldest first.
    pub sessions: Vec<Session>,
    /// The process of each client and the number of the session it shows. None: not known.
    pub clients: Option<Vec<(u32, u32)>>,
    /// Whether tmux ends with its last client. None: not known, as without a server.
    pub exit_unattached: Option<bool>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Session {
    pub key: SessionKey,
    /// At most 256 characters, any of them.
    pub name: String,
    /// How many clients show it.
    pub attached: u32,
    pub windows: u32,
    /// Whether the session can end when its last client goes.
    pub destroy_unattached: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PollProblem {
    NoTmux,
    /// Older than 3.0.
    TooOld,
    /// The user may not speak to this tmux.
    NotAllowed,
    /// Not a whole answer, or an error that this program does not know.
    Garbled,
}

/// Without the names of the sessions.
impl fmt::Debug for Found {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Found ({} sessions)", self.sessions.len())
    }
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Session ({:?})", self.key)
    }
}

/// Asks for all sessions. It never starts tmux.
pub fn script(mark: &Mark) -> Script {
    let n = mark.as_str();
    let session = [
        "pid",
        "start_time",
        "session_id",
        "session_created",
        "session_attached",
        "window_id",
        "pane_id",
        "destroy-unattached",
        "session_name",
    ];
    let client = ["pid", "start_time", "client_pid", "session_id"];
    let format = |names: &[&str]| {
        let fields: Vec<_> = names.iter().map(|name| format!("#{{{name}}}")).collect();
        fields.join(n)
    };
    let (session, client) = (format(&session), format(&client));
    let [panes_errors, clients_errors, exit_errors] =
        ["P", "C", "X"].map(|kind| mark.errors_begin(kind));
    Script::new(
        mark,
        &format!(
            "echo \"{n}V$(tmux -V </dev/null)\"\n\
             {panes_errors}\n\
             tmux -u list-panes -a -F '{n}<{session}{n}>' </dev/null\n\
             echo \"{n}P$?\"\n\
             {clients_errors}\n\
             tmux -u list-clients -F '{n}[{client}{n}]' </dev/null\n\
             echo \"{n}C$?\"\n\
             {exit_errors}\n\
             echo \"{n}X$(tmux -u show-options -s -v exit-unattached </dev/null)\""
        ),
    )
}
