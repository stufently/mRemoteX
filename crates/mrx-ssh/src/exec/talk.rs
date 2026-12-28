//! What goes through the channel of a command.

use russh::client::Msg;
use russh::{ChannelMsg, ChannelReadHalf, ChannelWriteHalf};

use super::{ExecError, ExecOutput, ExecResult};
use crate::exit::{Exit, Next};

/// Runs the command to its end. `closed`: the server has closed the channel.
pub(super) async fn talk(
    reader: &mut ChannelReadHalf,
    writer: &ChannelWriteHalf<Msg>,
    command: &'static str,
    stdin: Vec<u8>,
    bytes: usize,
    closed: &mut bool,
) -> ExecResult {
    let asked = writer.exec(true, command).await;
    asked.map_err(|_| ExecError::Lost)?;
    let feeding = async {
        // The reader sees why this fails.
        let _ = writer.data_bytes(stdin).await;
        let _ = writer.eof().await;
    };
    let reading = read(reader, bytes, closed);
    tokio::pin!(feeding, reading);
    let mut fed = false;
    // A command can end without reading its input, or write before it has read it.
    loop {
        tokio::select! {
            biased;
            result = &mut reading => return result,
            () = &mut feeding, if !fed => fed = true,
        }
    }
}

async fn read(reader: &mut ChannelReadHalf, bytes: usize, closed: &mut bool) -> ExecResult {
    let mut output = ExecOutput::default();
    let mut exit = Exit::default();
    let mut started = false;
    loop {
        let message = match exit.next(reader).await {
            Next::Message(message) => message,
            Next::Silence => break,
            // Even after the exit status: more output could have come.
            Next::Gone => return Err(ExecError::Lost),
        };
        let room = bytes - output.stdout.len() - output.stderr.len();
        let (part, data) = match message {
            ChannelMsg::Data { data } => (&mut output.stdout, data),
            ChannelMsg::ExtendedData { data, .. } => (&mut output.stderr, data),
            ChannelMsg::Failure => return Err(ExecError::NoChannel),
            ChannelMsg::Success => {
                started = true;
                continue;
            }
            ChannelMsg::Close => {
                *closed = true;
                let empty = output.stdout.is_empty() && output.stderr.is_empty();
                if !started && empty && !exit.has_come() {
                    return Err(ExecError::Lost);
                }
                break;
            }
            other => {
                exit.note(&other);
                continue;
            }
        };
        if data.len() > room {
            return Err(ExecError::TooLong);
        }
        part.extend_from_slice(&data);
        exit.output_came();
    }
    output.status = exit.status;
    Ok(output)
}
