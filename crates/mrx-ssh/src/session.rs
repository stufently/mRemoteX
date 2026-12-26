//! A session from the first packet to the last event.

use std::sync::Arc;

use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot, watch};
use tokio_util::sync::CancellationToken;

use crate::auth::{Account, Credentials, log_in};
use crate::error::SshError;
use crate::hostkey::{HostId, HostKeyStore};
use crate::login::LoginPrompt;
use crate::request::{ConnectRequest, PtySize};
use crate::shell::{self, Commands};
use crate::transport::{Connector, Deadline};

#[derive(Debug)]
pub enum SessionEvent {
    /// The shell has started.
    Connected,
    /// The shell has ended, or `close()` was called: then there is no status.
    Closed {
        exit_status: Option<u32>,
    },
    Failed(SshError),
}

/// Receives everything that happens in a session, in order, on a thread of the
/// runtime. While a call runs, no more output is read, so a slow sink slows the
/// server down.
pub trait SessionSink: Send + 'static {
    /// Takes at most 16 KB. Returns the reply of the terminal to the server.
    /// Replies are dropped when the server does not read them.
    fn on_output(&mut self, bytes: &[u8]) -> Vec<u8>;
    /// `Closed` or `Failed` comes exactly once and is the last call.
    fn on_event(&mut self, event: SessionEvent);
}

pub struct HostKeyQuestion {
    pub host: HostId,
    pub algorithm: String,
    /// As "ssh-keygen -l" prints it: "SHA256:...".
    pub fingerprint: String,
}

/// Asks the user about the key of an unknown host.
pub trait HostKeyPrompt: Send + Sync + 'static {
    /// Must not block. A dropped sender means "no". The sender sees the receiver
    /// closed when the session no longer needs the answer.
    fn ask(&self, question: HostKeyQuestion) -> oneshot::Receiver<bool>;
}

/// Controls a session. No method blocks. Dropping the handles does not end the
/// session: call `close()`.
#[derive(Clone)]
pub struct SessionHandle {
    input: mpsc::UnboundedSender<Vec<u8>>,
    size: watch::Sender<PtySize>,
    close: CancellationToken,
}

impl SessionHandle {
    /// Sends keyboard input. Input that comes before the shell starts waits for it.
    pub fn send(&self, bytes: Vec<u8>) {
        // After the end of the session nobody needs the input.
        let _ = self.input.send(bytes);
    }

    pub fn resize(&self, size: PtySize) {
        self.size.send_replace(size);
    }

    /// Ends the session in any phase, also when the server does not answer.
    pub fn close(&self) {
        self.close.cancel();
    }
}

/// Starts a session on the runtime and returns at once.
pub fn spawn_session(
    rt: &Handle,
    request: ConnectRequest,
    keys: Arc<HostKeyStore>,
    prompt: Arc<dyn HostKeyPrompt>,
    login: Arc<dyn LoginPrompt>,
    mut sink: Box<dyn SessionSink>,
) -> SessionHandle {
    let (input, input_receiver) = mpsc::unbounded_channel();
    let (size, size_receiver) = watch::channel(request.size);
    let close = CancellationToken::new();
    let handle = SessionHandle {
        input,
        size,
        close: close.clone(),
    };
    let commands = Commands {
        input: input_receiver,
        size: size_receiver,
    };
    rt.spawn(async move {
        let deadline = Deadline::none();
        // Cancelled when this task ends for any reason, a panic too.
        let end = CancellationToken::new();
        let _guard = end.clone().drop_guard();
        let prompts = Prompts {
            host_key: prompt,
            login,
        };
        let result = tokio::select! {
            biased;
            () = close.cancelled() => Ok(None),
            () = deadline.passed() => Err(SshError::ConnectTimeout),
            result = serve(request, keys, prompts, commands, &deadline, end, &mut *sink) => result,
        };
        sink.on_event(match result {
            Ok(exit_status) => SessionEvent::Closed { exit_status },
            Err(error) => SessionEvent::Failed(error),
        });
    });
    handle
}

/// Who answers the questions.
struct Prompts {
    host_key: Arc<dyn HostKeyPrompt>,
    login: Arc<dyn LoginPrompt>,
}

async fn serve(
    request: ConnectRequest,
    keys: Arc<HostKeyStore>,
    prompts: Prompts,
    commands: Commands,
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
    let (mut server, incoming) = connector.connect().await?;

    let account = Account {
        host,
        user: request.user,
        prompt: &*prompts.login,
        deadline,
        limit: request.timeouts.auth,
    };
    log_in(&mut server, incoming, account, credentials).await?;
    let channel = server
        .channel_open_session()
        .await
        .map_err(|error| SshError::protocol(&error))?;
    shell::run(channel, commands, deadline, sink).await
}
