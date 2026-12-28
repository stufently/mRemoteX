//! What goes to the server: input, replies and the size of the terminal.

use std::sync::Arc;

use russh::ChannelWriteHalf;
use russh::client::Msg;
use tokio::sync::{Mutex, mpsc, watch};

use super::replies::Reply;
use crate::request::{Program, PtySize};

/// One queue for both: only its order tells input for a program from input before it.
pub(crate) enum Command {
    Input(Vec<u8>),
    Start(Program),
}

/// What the owner of the session wants to send.
pub(crate) struct Commands {
    pub(crate) queue: mpsc::UnboundedReceiver<Command>,
    pub(crate) size: watch::Receiver<PtySize>,
}

impl Commands {
    /// Waits for a program. Input that comes before it is for nobody.
    pub(crate) async fn next_program(&mut self) -> Program {
        loop {
            match self.queue.recv().await {
                Some(Command::Start(program)) => return program,
                Some(Command::Input(_)) => {}
                // Without a handle the session goes on until the connection ends.
                None => std::future::pending().await,
            }
        }
    }

    /// Drops what was meant for a program that has ended.
    pub(crate) fn forget(&mut self) {
        while self.queue.try_recv().is_ok() {}
    }
}

/// Ends with an error of the channel. The reader sees the reason. Holds the commands as long
/// as it runs.
pub(super) async fn write(
    writer: Arc<ChannelWriteHalf<Msg>>,
    commands: Arc<Mutex<Commands>>,
    mut replies: mpsc::UnboundedReceiver<Reply>,
) -> Result<(), russh::Error> {
    let mut commands = commands.lock().await;
    let Commands { queue, size } = &mut *commands;
    loop {
        tokio::select! {
            biased;
            Ok(()) = size.changed() => resize(&writer, size).await?,
            Some(command) = queue.recv() => match command {
                Command::Input(bytes) => send(&writer, bytes, size).await?,
                // One program at a time.
                Command::Start(_) => {}
            },
            Some(reply) = replies.recv() => send(&writer, reply.bytes, size).await?,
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
