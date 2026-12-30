//! Tabs that show a session of tmux. First one command over the connection finds the session, and
//! only its answer starts the client: a server may allow no more than one at a time.

mod again;
mod choosing;
mod created;
mod creating;
mod follow;
mod losing;
mod monitor;
mod own;
mod sink;
mod steps;
mod tab;
mod wanted;

use std::time::Duration;

use mrx_core::{Account, SavedSession};
use mrx_ssh::{ExecError, ExecLimits, ExecOutput};
use mrx_tmux::poll::{self, Found, PollProblem};
use mrx_tmux::{Mark, SessionKey};
use tokio::sync::oneshot;

pub use choosing::Choosing;
pub use creating::Creating;
pub use monitor::{
    AtStake, Conn, Ending, Line, Now, OwnEnd, Printed, Sessions, SessionsEvent, State,
    known_sessions,
};
pub use own::{OwnLine, Silent};
pub use sink::{Client, ClientSink};
pub use tab::TmuxTab;
pub use wanted::Wanted;

/// For the list of the sessions.
pub const POLL_LIMITS: ExecLimits = ExecLimits {
    time: Duration::from_secs(10),
    bytes: 1024 * 1024,
};

type Answer = oneshot::Receiver<Result<ExecOutput, ExecError>>;

/// Why nobody knows the sessions of a server.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unknown {
    Command(ExecError),
    Answer(PollProblem),
}

pub fn read(mark: &Mark, answer: Result<ExecOutput, ExecError>) -> Result<Found, Unknown> {
    let output = answer.map_err(Unknown::Command)?;
    poll::read(mark, &output.stdout, &output.stderr).map_err(Unknown::Answer)
}

/// For one call. None: the system gives no random numbers.
pub fn new_mark() -> Option<Mark> {
    let mut random = [0; 8];
    getrandom::fill(&mut random).ok()?;
    Some(Mark::new(random))
}

pub fn key(session: &SavedSession) -> SessionKey {
    SessionKey {
        server_pid: session.pid,
        server_start: session.start,
        id: session.id,
        created: session.created,
    }
}

/// A session that this login has found.
pub fn saved(key: &SessionKey, name: String, account: Account) -> SavedSession {
    SavedSession {
        pid: key.server_pid,
        start: key.server_start,
        id: key.id,
        created: key.created,
        name,
        host: account.host,
        port: account.port,
        user: account.user,
    }
}

/// The login that has found the session.
pub fn account(session: &SavedSession) -> Account {
    Account {
        host: session.host.clone(),
        port: session.port,
        user: session.user.clone(),
    }
}
