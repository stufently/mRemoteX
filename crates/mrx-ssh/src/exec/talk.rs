//! What goes through the channel of a command.

use russh::client::Msg;
use russh::{ChannelMsg, ChannelReadHalf, ChannelWriteHalf};

use super::{ExecError, ExecOutput, ExecResult};
use crate::exit::Exit;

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
    while let Some(message) = exit.next(reader).await {
        let room = bytes - output.stdout.len() - output.stderr.len();
        let (part, data) = match message {
            ChannelMsg::Data { data } => (&mut output.stdout, data),
            ChannelMsg::ExtendedData { data, .. } => (&mut output.stderr, data),
            ChannelMsg::Failure => return Err(ExecError::NoChannel),
            ChannelMsg::Close => {
                *closed = true;
                output.status = exit.status;
                return Ok(output);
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
    if !exit.has_come() {
        return Err(ExecError::Lost);
    }
    output.status = exit.status;
    Ok(output)
}
