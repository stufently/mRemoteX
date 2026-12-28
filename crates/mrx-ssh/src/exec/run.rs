//! Runs the commands. Never in the task that calls the sink: a slow sink would stop them.

use std::sync::Arc;
use std::time::Duration;

use russh::client::{Handle, Msg};
use russh::{Channel, ChannelReadHalf, ChannelWriteHalf, Sig};
use tokio::sync::mpsc;
use tokio::task::JoinSet;
use tokio::time::{sleep, timeout};

use super::talk::talk;
use super::{ExecError, Job};
use crate::channel;
use crate::transport::ServerCheck;

/// How long the server may take to end a command that has reached a limit.
const GRACE: Duration = Duration::from_secs(1);

/// Runs the commands side by side. Dropping the future ends them all.
pub(crate) async fn serve(
    server: Arc<Handle<ServerCheck>>,
    mut jobs: mpsc::UnboundedReceiver<Job>,
) {
    let mut running = JoinSet::new();
    loop {
        tokio::select! {
            Some(job) = jobs.recv() => {
                running.spawn(run(server.clone(), job));
            }
            Some(_) = running.join_next() => {}
            else => return,
        }
    }
}

async fn run(server: Arc<Handle<ServerCheck>>, job: Job) {
    let limit = sleep(job.limits.time);
    let opening = channel::open(&server);
    tokio::pin!(limit, opening);
    let channel = tokio::select! {
        biased;
        opened = &mut opening => match opened {
            Ok(channel) => channel,
            Err(error) => return job.answer.give(Err(refusal(&error))),
        },
        () = &mut limit => {
            job.answer.give(Err(ExecError::Timeout));
            // The server can still open it, and then it would stay.
            if let Ok(channel) = opening.await {
                close(channel).await;
            }
            return;
        }
    };

    let (mut reader, writer) = channel.split();
    let mut closed = false;
    let bytes = job.limits.bytes;
    let result = tokio::select! {
        biased;
        result = talk(&mut reader, &writer, job.command, job.stdin, bytes, &mut closed) => result,
        () = &mut limit => Err(ExecError::Timeout),
    };
    // The answer comes after the end of the channel: a server with room for one can then open
    // the next.
    if closed || timeout(GRACE, stop(&mut reader, &writer)).await.is_ok() {
        return job.answer.give(result);
    }
    let closing = writer.close();
    tokio::pin!(closing);
    let sent = timeout(GRACE, &mut closing).await.is_ok();
    job.answer.give(result);
    if !sent {
        let _ = closing.await;
    }
    drain(&mut reader).await;
}

/// sshd with MaxSessions 1 and an open terminal: `ChannelOpenFailure(ConnectFailed)`.
fn refusal(error: &russh::Error) -> ExecError {
    match error {
        russh::Error::ChannelOpenFailure(_) => ExecError::NoChannel,
        _ => ExecError::Lost,
    }
}

/// Ends the command and waits until the server has closed the channel. Closing it alone would
/// leave the command running, and sshd counts it among the sessions until it ends.
async fn stop(reader: &mut ChannelReadHalf, writer: &ChannelWriteHalf<Msg>) {
    // An error means that the connection is gone. The reader sees that, too.
    let _ = writer.signal(Sig::TERM).await;
    while reader.wait().await.is_some() {}
}

async fn close(channel: Channel<Msg>) {
    let (mut reader, writer) = channel.split();
    let _ = writer.close().await;
    drain(&mut reader).await;
}

/// russh keeps the queue of a channel that it has closed itself. What is in it and still on
/// its way must not stay in the memory.
async fn drain(reader: &mut ChannelReadHalf) {
    let _ = timeout(GRACE, async { while reader.wait().await.is_some() {} }).await;
}
