//! A shell in a remote PTY: one task reads its output, another writes to it.

use std::sync::Arc;
use std::time::Duration;

use russh::client::Msg;
use russh::{Channel, ChannelMsg, ChannelReadHalf, ChannelWriteHalf, Pty};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc, watch};
use tokio::task::{JoinSet, yield_now};
use tokio::time::{Instant, timeout_at};

use crate::error::SshError;
use crate::request::PtySize;
use crate::session::{SessionEvent, SessionSink};
use crate::transport::Deadline;

const TERM: &str = "xterm-256color";
/// The terminal is always UTF-8. Without this, Backspace in a program that has no line
/// editor of its own (cat, read) takes one byte and not one letter.
const TERMINAL_MODES: [(Pty, u32); 1] = [(Pty::IUTF8, 1)];
/// The largest piece of output for one call of the sink.
const MAX_OUTPUT: usize = 16 * 1024;
/// How much output may come before the shell is confirmed. No honest server comes
/// close. More is an error: with a gap in it, the output could be cut inside an
/// escape sequence.
const MAX_EARLY: usize = 64 * 1024;
/// How many bytes of replies may wait for the server.
const MAX_REPLIES: usize = 64 * 1024;
/// How long to wait for more output after the exit of the shell. Some servers never
/// close the channel.
const EXIT_SILENCE: Duration = Duration::from_secs(3);

/// What the owner of the session wants to send.
pub(crate) struct Commands {
    pub(crate) input: mpsc::UnboundedReceiver<Vec<u8>>,
    pub(crate) size: watch::Receiver<PtySize>,
}

/// What the server has said about the end of the shell.
#[derive(Default)]
struct Exit {
    status: Option<u32>,
    /// When the shell ended or the last output after that came.
    quiet_since: Option<Instant>,
}

impl Exit {
    fn note(&mut self, message: &ChannelMsg) {
        match message {
            ChannelMsg::ExitStatus { exit_status } => self.status = Some(*exit_status),
            ChannelMsg::ExitSignal { .. } => {}
            _ => return,
        }
        self.quiet_since.get_or_insert_with(Instant::now);
    }

    fn output_came(&mut self) {
        if let Some(since) = &mut self.quiet_since {
            *since = Instant::now();
        }
    }

    /// The next message, or nothing if the channel is gone or quiet for too long.
    async fn next(&self, reader: &mut ChannelReadHalf) -> Option<ChannelMsg> {
        match self.quiet_since {
            Some(since) => timeout_at(since + EXIT_SILENCE, reader.wait())
                .await
                .unwrap_or(None),
            None => reader.wait().await,
        }
    }
}

/// Runs a shell until the server closes the channel, or until no more output comes
/// after the exit of the shell. Gives the exit status.
/// Dropping the future stops the writing task too.
pub(crate) async fn run(
    channel: Channel<Msg>,
    mut commands: Commands,
    deadline: &Deadline,
    sink: &mut dyn SessionSink,
) -> Result<Option<u32>, SshError> {
    let (mut reader, writer) = channel.split();
    let (early, mut exit) = open(&mut reader, &writer, &mut commands).await?;
    deadline.clear();
    sink.on_event(SessionEvent::Connected);

    let (replies, waiting) = reply_queue();
    let mut tasks = JoinSet::new();
    tasks.spawn(write(writer, commands, waiting));

    show(&early, sink, &replies).await;
    exit.output_came();
    while let Some(message) = exit.next(&mut reader).await {
        match message {
            ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. } => {
                show(&data, sink, &replies).await;
                exit.output_came();
            }
            ChannelMsg::Close => return Ok(exit.status),
            other => exit.note(&other),
        }
    }
    match exit.quiet_since {
        Some(_) => Ok(exit.status),
        None => Err(SshError::ConnectionLost),
    }
}

/// Asks for a PTY and a shell. Gives what came before the answer: output, and the
/// exit of a shell that ended at once.
async fn open(
    reader: &mut ChannelReadHalf,
    writer: &ChannelWriteHalf<Msg>,
    commands: &mut Commands,
) -> Result<(Vec<u8>, Exit), SshError> {
    let mut early = Vec::new();
    let mut exit = Exit::default();
    let (cols, rows) = commands.size.borrow_and_update().at_least_one();
    writer
        .request_pty(true, TERM, cols, rows, 0, 0, &TERMINAL_MODES)
        .await
        .map_err(|error| SshError::protocol(&error))?;
    confirm(reader, "a terminal", &mut early, &mut exit).await?;
    writer
        .request_shell(true)
        .await
        .map_err(|error| SshError::protocol(&error))?;
    confirm(reader, "a shell", &mut early, &mut exit).await?;
    Ok((early, exit))
}

async fn confirm(
    reader: &mut ChannelReadHalf,
    what: &str,
    early: &mut Vec<u8>,
    exit: &mut Exit,
) -> Result<(), SshError> {
    loop {
        match reader.wait().await {
            Some(ChannelMsg::Success) => return Ok(()),
            Some(ChannelMsg::Failure) => {
                return Err(SshError::Protocol(format!("the server refused {what}")));
            }
            Some(ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. }) => {
                if early.len() + data.len() > MAX_EARLY {
                    return Err(SshError::Protocol(
                        "too much output before the shell started".to_owned(),
                    ));
                }
                early.extend_from_slice(&data);
            }
            Some(ChannelMsg::Close) | None => return Err(SshError::ConnectionLost),
            Some(other) => exit.note(&other),
        }
    }
}

async fn show(data: &[u8], sink: &mut dyn SessionSink, replies: &Replies) {
    for part in data.chunks(MAX_OUTPUT) {
        replies.offer(sink.on_output(part));
        // A flood must leave room for close() and for the writing task.
        yield_now().await;
    }
}

/// Replies of the terminal to the server, bounded by bytes. A server that asks
/// without reading the answers loses them; reading its output never waits.
struct Replies {
    queue: mpsc::UnboundedSender<Reply>,
    room: Arc<Semaphore>,
}

struct Reply {
    bytes: Vec<u8>,
    /// Given back when the reply is written.
    _room: OwnedSemaphorePermit,
}

fn reply_queue() -> (Replies, mpsc::UnboundedReceiver<Reply>) {
    let (queue, waiting) = mpsc::unbounded_channel();
    let room = Arc::new(Semaphore::new(MAX_REPLIES));
    (Replies { queue, room }, waiting)
}

impl Replies {
    /// Takes the whole reply or nothing: half an escape sequence is garbage.
    fn offer(&self, bytes: Vec<u8>) {
        if bytes.is_empty() || bytes.len() > MAX_REPLIES {
            return;
        }
        let room = self.room.clone().try_acquire_many_owned(bytes.len() as u32);
        if let Ok(room) = room {
            let _ = self.queue.send(Reply { bytes, _room: room });
        }
    }
}

/// Ends with an error of the channel. The reader sees the reason.
async fn write(
    writer: ChannelWriteHalf<Msg>,
    commands: Commands,
    mut replies: mpsc::UnboundedReceiver<Reply>,
) -> Result<(), russh::Error> {
    let Commands {
        mut input,
        mut size,
    } = commands;
    loop {
        tokio::select! {
            biased;
            Ok(()) = size.changed() => resize(&writer, &mut size).await?,
            Some(bytes) = input.recv() => send(&writer, bytes, &mut size).await?,
            Some(reply) = replies.recv() => send(&writer, reply.bytes, &mut size).await?,
            else => return Ok(()),
        }
    }
}

/// The server may take its time to accept the bytes. Resizing goes on meanwhile.
async fn send(
    writer: &ChannelWriteHalf<Msg>,
    bytes: Vec<u8>,
    size: &mut watch::Receiver<PtySize>,
) -> Result<(), russh::Error> {
    let sending = writer.data_bytes(bytes);
    tokio::pin!(sending);
    loop {
        tokio::select! {
            biased;
            sent = &mut sending => return sent,
            Ok(()) = size.changed() => resize(writer, size).await?,
        }
    }
}

async fn resize(
    writer: &ChannelWriteHalf<Msg>,
    size: &mut watch::Receiver<PtySize>,
) -> Result<(), russh::Error> {
    let (cols, rows) = size.borrow_and_update().at_least_one();
    writer.window_change(cols, rows, 0, 0).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_are_bounded_by_bytes() {
        let (replies, mut waiting) = reply_queue();
        replies.offer(Vec::new());
        replies.offer(vec![0; MAX_REPLIES + 1]);
        assert!(waiting.try_recv().is_err());

        replies.offer(vec![1; MAX_REPLIES - 1]);
        replies.offer(vec![2; 2]);
        replies.offer(vec![3; 1]);
        let first = waiting.try_recv().unwrap();
        assert_eq!(first.bytes[0], 1);
        assert_eq!(waiting.try_recv().unwrap().bytes, [3]);
        assert!(waiting.try_recv().is_err());

        // Still being written, so there is no room yet.
        replies.offer(vec![4; MAX_REPLIES - 1]);
        assert!(waiting.try_recv().is_err());
        drop(first);
        replies.offer(vec![5; MAX_REPLIES - 1]);
        assert_eq!(waiting.try_recv().unwrap().bytes[0], 5);
    }
}
