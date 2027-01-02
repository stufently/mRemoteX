//! Runs the commands. Never in the task that calls the sink: a slow sink would stop them.

use std::sync::Arc;
use std::time::Duration;

use russh::client::{Handle, Msg};
use russh::{ChannelReadHalf, ChannelWriteHalf, Sig};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc};
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep, timeout};

use super::talk::talk;
use super::{Answer, ExecError, ExecResult, Job};
use crate::channel;
use crate::transport::ServerCheck;

/// How long the server may take to end a command that has reached a limit.
const GRACE: Duration = Duration::from_secs(1);

/// How many commands may have a channel. russh forgets a channel only after the close of the
/// server, so with a server that never answers they would pile up.
const PLACES: usize = 8;

/// Runs the commands side by side. Dropping the future ends them all.
pub(crate) async fn serve(
    server: Arc<Handle<ServerCheck>>,
    mut jobs: mpsc::UnboundedReceiver<Job>,
) {
    let places = Arc::new(Semaphore::new(PLACES));
    let mut running = JoinSet::new();
    loop {
        tokio::select! {
            Some(job) = jobs.recv() => match places.clone().try_acquire_owned() {
                Ok(place) => {
                    running.spawn(run(server.clone(), job, place));
                }
                Err(_) => job.answer.give(Err(ExecError::NoChannel)),
            },
            Some(_) = running.join_next() => {}
            else => return,
        }
    }
}

async fn run(server: Arc<Handle<ServerCheck>>, job: Job, place: OwnedSemaphorePermit) {
    let Job {
        transfer,
        command,
        stdin,
        limits,
        mut answer,
    } = job;
    let limit = sleep(limits.time);
    let opening = channel::open(&server);
    tokio::pin!(limit, opening);
    let opened = tokio::select! {
        biased;
        opened = &mut opening => opened,
        () = &mut limit => {
            answer.send(Err(ExecError::Timeout));
            // The server can still open it, and then it would stay.
            opening.await
        }
    };
    let channel = match opened {
        Ok(channel) => channel,
        Err(error) => {
            drop(place);
            return answer.give(Err(refusal(&error)));
        }
    };

    if let Some(task) = transfer {
        if answer.0.is_none() {
            let _ = channel.close().await;
            return;
        }
        let work = async move {
            channel
                .request_subsystem(true, "sftp")
                .await
                .map_err(|_| ExecError::NoChannel)?;
            task(channel.into_stream()).await
        };
        let result = tokio::time::timeout_at(limit.deadline(), work)
            .await
            .unwrap_or(Err(ExecError::Timeout));
        return answer.give(result);
    }
    let (mut reader, writer) = channel.split();
    let mut closed = false;
    let result = if limit.deadline() <= Instant::now() {
        Err(ExecError::Timeout)
    } else {
        tokio::select! {
            biased;
            result = talk(&mut reader, &writer, command, stdin, limits.bytes, &mut closed) => result,
            () = &mut limit => Err(ExecError::Timeout),
        }
    };
    // The answer comes after the end of the channel: a server with room for one can then open
    // the next.
    if closed || timeout(GRACE, stop(&mut reader, &writer)).await.is_ok() {
        drop(place);
        return answer.give(result);
    }
    place.forget();
    leave(reader, writer, answer, result).await;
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

/// Closes a channel that the server does not close.
async fn leave(
    mut reader: ChannelReadHalf,
    writer: ChannelWriteHalf<Msg>,
    answer: Answer,
    result: ExecResult,
) {
    let closing = writer.close();
    tokio::pin!(closing);
    let sent = timeout(GRACE, &mut closing).await.is_ok();
    answer.give(result);
    if !sent {
        let _ = closing.await;
    }
    drain(&mut reader).await;
}

/// russh keeps the queue of a channel that it has closed itself. What is in it and still on
/// its way must not stay in the memory.
async fn drain(reader: &mut ChannelReadHalf) {
    let _ = timeout(GRACE, async { while reader.wait().await.is_some() {} }).await;
}
