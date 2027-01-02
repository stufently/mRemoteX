//! A session from the first packet to the last event.

mod run;

use std::sync::Arc;

use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot, watch};
use tokio_util::sync::CancellationToken;

use crate::error::SshError;
use crate::exec::{ExecError, ExecLimits, ExecOutput, Job};
use crate::hostkey::{HostId, HostKeyStore};
use crate::login::LoginPrompt;
use crate::request::{ConnectRequest, Program, PtySize};
use crate::shell::{Command, Commands};
use crate::transport::Deadline;
use run::{Orders, Prompts, serve};

#[derive(Debug)]
pub enum SessionEvent {
    /// Only with `Begin::Wait`: the login is over, and no program runs yet.
    LoggedIn,
    /// The shell or another program has started.
    Connected,
    /// Only with `Begin::Wait`: the program has ended, and the connection is still there. Not
    /// after `Program::LastShell`.
    Exited {
        exit_status: Option<u32>,
    },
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
    commands: mpsc::UnboundedSender<Command>,
    jobs: mpsc::UnboundedSender<Job>,
    size: watch::Sender<PtySize>,
    close: CancellationToken,
}

impl SessionHandle {
    /// Sends keyboard input. Input that comes before the shell starts waits for it. With
    /// `Begin::Wait` it waits only after `start`: without a program it is dropped.
    pub fn send(&self, bytes: Vec<u8>) {
        // After the end of the session nobody needs the input.
        let _ = self.commands.send(Command::Input(bytes));
    }

    /// With `Begin::Wait`, runs a program in the terminal: `Connected` follows, or the session
    /// fails. Before the login it waits. With `Begin::Shell` and while a program runs it does
    /// nothing. Call it again only after `Exited`: a call before that event can be dropped,
    /// also when the program has already ended.
    pub fn start(&self, program: Program) {
        let _ = self.commands.send(Command::Start(program));
    }

    /// Runs a command next to the terminal, on the same connection. Several run side by side.
    /// Before the login, or before the shell of `Begin::Shell`, it waits, and its time does not
    /// count yet. There is always an answer, after the end of the session `Lost`.
    ///
    /// One connection has room for eight commands at a time; one more gets `NoChannel` at once.
    /// A command gives its place back when the server closes its channel or refuses to open
    /// it. If the server leaves the channel open after the end of the command, the place is
    /// lost until the connection ends, and so is that of a channel that it never opens.
    pub fn exec(
        &self,
        command: &'static str,
        stdin: Vec<u8>,
        limits: ExecLimits,
    ) -> oneshot::Receiver<Result<ExecOutput, ExecError>> {
        let (job, answer) = Job::new(command, stdin, limits);
        // A job that nobody takes answers by itself.
        let _ = self.jobs.send(job);
        answer
    }

    /// One SFTP operation on this authenticated connection, cancelled with the session.
    pub fn sftp<F, Fut>(&self, task: F) -> oneshot::Receiver<Result<ExecOutput, ExecError>>
    where
        F: FnOnce(russh::ChannelStream<russh::client::Msg>) -> Fut + Send + 'static,
        Fut: Future<Output = Result<ExecOutput, ExecError>> + Send + 'static,
    {
        let (job, result) = Job::transfer(Box::new(move |stream| Box::pin(task(stream))));
        let _ = self.jobs.send(job);
        result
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
    let (commands, queue) = mpsc::unbounded_channel();
    let (jobs, jobs_receiver) = mpsc::unbounded_channel();
    let (size, size_receiver) = watch::channel(request.size);
    let close = CancellationToken::new();
    let handle = SessionHandle {
        commands,
        jobs,
        size,
        close: close.clone(),
    };
    let orders = Orders {
        commands: Commands {
            queue,
            size: size_receiver,
        },
        jobs: jobs_receiver,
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
            result = serve(request, keys, prompts, orders, &deadline, end, &mut *sink) => result,
        };
        sink.on_event(match result {
            Ok(exit_status) => SessionEvent::Closed { exit_status },
            Err(error) => SessionEvent::Failed(error),
        });
    });
    handle
}
