//! The steps of a session: the login, then its programs.

use std::sync::Arc;

use tokio::sync::{Mutex, mpsc};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

use super::{HostKeyPrompt, SessionEvent, SessionSink};
use crate::auth::{Account, Credentials, log_in};
use crate::error::SshError;
use crate::exec::{self, Job};
use crate::hostkey::{HostId, HostKeyStore};
use crate::login::LoginPrompt;
use crate::request::{Begin, ConnectRequest, Program};
use crate::shell::{self, Commands};
use crate::transport::{Connection, Connector, Deadline};

/// Who answers the questions.
pub(super) struct Prompts {
    pub(super) host_key: Arc<dyn HostKeyPrompt>,
    pub(super) login: Arc<dyn LoginPrompt>,
}

/// What the owner of the session wants, as it comes from the handle.
pub(super) struct Orders {
    pub(super) commands: Commands,
    pub(super) jobs: mpsc::UnboundedReceiver<Job>,
}

pub(super) async fn serve(
    request: ConnectRequest,
    keys: Arc<HostKeyStore>,
    prompts: Prompts,
    orders: Orders,
    deadline: &Deadline,
    end: CancellationToken,
    sink: &mut dyn SessionSink,
) -> Result<Option<u32>, SshError> {
    // Before the connection: a wrong passphrase needs no server.
    let read_limit = request.timeouts.save;
    let credentials = Credentials::load(request.auth, &*prompts.login, read_limit).await?;
    let host = HostId::new(&request.host, request.port);
    let connector = Connector {
        host: host.clone(),
        keys,
        prompt: prompts.host_key,
        timeouts: request.timeouts,
        keepalive: request.keepalive,
        deadline: deadline.clone(),
        end,
    };
    let Connection {
        mut server,
        incoming,
        gone,
    } = connector.connect().await?;

    let limit = request.timeouts.auth;
    let account = Account {
        host,
        user: request.user,
        prompt: &*prompts.login,
        deadline,
        limit,
    };
    log_in(&mut server, incoming, account, credentials).await?;

    let server = Arc::new(server);
    let commands = Arc::new(Mutex::new(orders.commands));
    // Dropped with this future, and all commands with it.
    let mut execs = JoinSet::new();
    let serve_execs = exec::serve(server.clone(), orders.jobs);
    if request.begin == Begin::Shell {
        let mut shell = shell::start(&server, Program::Shell, &commands).await?;
        deadline.clear();
        sink.on_event(SessionEvent::Connected);
        // Not before: a server with room for one channel must give it to the shell.
        execs.spawn(serve_execs);
        return Ok(shell.run(&commands, sink).await?.status);
    }

    deadline.clear();
    sink.on_event(SessionEvent::LoggedIn);
    execs.spawn(serve_execs);
    loop {
        let program = tokio::select! {
            biased;
            () = gone.cancelled() => return Err(SshError::ConnectionLost),
            program = async { commands.lock().await.next_program().await } => program,
        };
        let is_last = program == Program::LastShell;
        deadline.set(limit);
        let mut running = shell::start(&server, program, &commands).await?;
        deadline.clear();
        sink.on_event(SessionEvent::Connected);
        let ended = running.run(&commands, sink).await?;
        if is_last {
            return Ok(ended.status);
        }
        if ended.lost {
            return Err(SshError::ConnectionLost);
        }
        running.close().await;
        commands.lock().await.forget();
        sink.on_event(SessionEvent::Exited {
            exit_status: ended.status,
        });
    }
}
