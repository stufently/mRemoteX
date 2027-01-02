//! Commands next to the terminal, each on a channel of its own.

mod run;
mod talk;

use std::fmt;
use std::time::Duration;

use tokio::sync::oneshot;

pub(crate) use run::serve;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ExecLimits {
    /// From the opening of the channel to its end. The answer can come up to two seconds
    /// later: the command is ended first.
    pub time: Duration,
    /// Of output and errors together.
    pub bytes: usize,
}

#[derive(Clone, PartialEq, Eq, Default)]
pub struct ExecOutput {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    /// None: a signal has ended the command, or the server did not say.
    pub status: Option<u32>,
}

/// Without the output: it can have names that are nobody's business.
impl fmt::Debug for ExecOutput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            stdout,
            stderr,
            status,
        } = self;
        let (stdout, stderr) = (stdout.len(), stderr.len());
        write!(f, "ExecOutput ({stdout} + {stderr} bytes, {status:?})")
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, thiserror::Error)]
pub enum ExecError {
    /// The server has no room for another channel or runs no commands, or eight commands of
    /// this connection have not given their places back.
    #[error("the server gives no channel for a command")]
    NoChannel,
    /// Nobody knows whether the command has run: it can leave in the last moment.
    #[error("the command did not end in time")]
    Timeout,
    #[error("the command wrote too much")]
    TooLong,
    /// Nobody knows how far the command has come.
    #[error("the connection ended before the command")]
    Lost,
}

pub(crate) type ExecResult = Result<ExecOutput, ExecError>;

/// Says `Lost` if it goes away without an answer: with the session, or in a panic.
struct Answer(Option<oneshot::Sender<ExecResult>>);

impl Answer {
    fn give(mut self, result: ExecResult) {
        self.send(result);
    }

    fn send(&mut self, result: ExecResult) {
        if let Some(sender) = self.0.take() {
            // Whoever has asked may be gone.
            let _ = sender.send(result);
        }
    }
}

impl Drop for Answer {
    fn drop(&mut self) {
        self.send(Err(ExecError::Lost));
    }
}

/// A command that waits for its turn.
pub(crate) struct Job {
    transfer: Option<Transfer>,
    command: &'static str,
    stdin: Vec<u8>,
    limits: ExecLimits,
    answer: Answer,
}

type Transfer = Box<
    dyn FnOnce(
            russh::ChannelStream<russh::client::Msg>,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ExecResult> + Send>>
        + Send,
>;
impl Job {
    pub(crate) fn transfer(task: Transfer) -> (Self, oneshot::Receiver<ExecResult>) {
        let (mut job, result) = Self::new(
            "",
            vec![],
            ExecLimits {
                time: Duration::from_secs(600),
                bytes: 0,
            },
        );
        job.transfer = Some(task);
        (job, result)
    }

    pub(crate) fn new(
        command: &'static str,
        stdin: Vec<u8>,
        limits: ExecLimits,
    ) -> (Self, oneshot::Receiver<ExecResult>) {
        let (sender, receiver) = oneshot::channel();
        let job = Self {
            transfer: None,
            command,
            stdin,
            limits,
            answer: Answer(Some(sender)),
        };
        (job, receiver)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_shows_no_output() {
        let output = ExecOutput {
            stdout: b"secret".to_vec(),
            stderr: b"secret too".to_vec(),
            status: Some(1),
        };
        assert_eq!(format!("{output:?}"), "ExecOutput (6 + 10 bytes, Some(1))");
    }
}
