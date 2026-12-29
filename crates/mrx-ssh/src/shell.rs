//! A program in a remote PTY: one task reads its output, another writes to it.

mod replies;
mod write;

use std::sync::Arc;

use russh::client::{Handle, Msg};
use russh::{ChannelMsg, ChannelReadHalf, ChannelWriteHalf, Pty};
use tokio::sync::Mutex;
use tokio::task::{JoinSet, yield_now};

use crate::channel;
use crate::error::SshError;
use crate::exit::{Exit, Next};
use crate::request::{Program, PtySize};
use crate::session::SessionSink;
use crate::transport::ServerCheck;
use replies::{Replies, reply_queue};
pub(crate) use write::{Command, Commands};

const TERM: &str = "xterm-256color";
/// The terminal is always UTF-8. Without this, Backspace in a program that has no line
/// editor of its own (cat, read) takes one byte and not one letter.
const TERMINAL_MODES: [(Pty, u32); 1] = [(Pty::IUTF8, 1)];
/// The largest piece of output for one call of the sink.
const MAX_OUTPUT: usize = 16 * 1024;
/// How much output may come before the program is confirmed. No honest server comes
/// close. More is an error: with a gap in it, the output could be cut inside an
/// escape sequence.
const MAX_EARLY: usize = 64 * 1024;

/// A program that the server has confirmed.
pub(crate) struct Running {
    reader: ChannelReadHalf,
    writer: Arc<ChannelWriteHalf<Msg>>,
    /// What came before the confirmation: output, and the exit of a program that ended at
    /// once.
    early: Vec<u8>,
    exit: Exit,
}

/// Asks for a PTY of the current size and for a program in it.
pub(crate) async fn start(
    server: &Handle<ServerCheck>,
    program: Program,
    commands: &Mutex<Commands>,
) -> Result<Running, SshError> {
    let failed = |error| SshError::protocol(&error);
    let channel = channel::open(server).await.map_err(failed)?;
    let (mut reader, writer) = channel.split();
    let mut early = Vec::new();
    let mut exit = Exit::default();
    let size: PtySize = *commands.lock().await.size.borrow_and_update();
    let (cols, rows) = size.at_least_one();
    writer
        .request_pty(true, TERM, cols, rows, 0, 0, &TERMINAL_MODES)
        .await
        .map_err(failed)?;
    confirm(&mut reader, "a terminal", &mut early, &mut exit).await?;
    let what = match program {
        Program::Shell | Program::LastShell => {
            writer.request_shell(true).await.map_err(failed)?;
            "a shell"
        }
        Program::Command(command) => {
            writer.exec(true, command).await.map_err(failed)?;
            "the program"
        }
    };
    confirm(&mut reader, what, &mut early, &mut exit).await?;
    Ok(Running {
        reader,
        writer: Arc::new(writer),
        early,
        exit,
    })
}

/// How a program has ended.
pub(crate) struct Ended {
    pub(crate) status: Option<u32>,
    /// The connection went right after the exit.
    pub(crate) lost: bool,
}

impl Running {
    /// Shows the output until the server closes the channel, or until no more comes after
    /// the exit of the program.
    /// Dropping the future stops the writing task too.
    pub(crate) async fn run(
        &mut self,
        commands: &Arc<Mutex<Commands>>,
        sink: &mut dyn SessionSink,
    ) -> Result<Ended, SshError> {
        let (replies, waiting) = reply_queue();
        let mut tasks = JoinSet::new();
        let writing = write::write(self.writer.clone(), commands.clone(), waiting);
        tasks.spawn(writing);

        let exit = &mut self.exit;
        show(&std::mem::take(&mut self.early), sink, &replies).await;
        exit.output_came();
        let lost = loop {
            match exit.next(&mut self.reader).await {
                Next::Message(
                    ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. },
                ) => {
                    show(&data, sink, &replies).await;
                    exit.output_came();
                }
                Next::Message(ChannelMsg::Close) | Next::Silence => break false,
                Next::Message(other) => exit.note(&other),
                Next::Gone if exit.has_come() => break true,
                Next::Gone => return Err(SshError::ConnectionLost),
            }
        };
        Ok(Ended {
            status: exit.status,
            lost,
        })
    }

    /// Gives the channel back. Does nothing if the server has closed it.
    pub(crate) async fn close(self) {
        // An error means that the connection is gone.
        let _ = self.writer.close().await;
    }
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
                        "too much output before the program started".to_owned(),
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
