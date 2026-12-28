//! The end of a program on the server.

use std::time::Duration;

use russh::{ChannelMsg, ChannelReadHalf};
use tokio::time::{Instant, timeout_at};

/// How long to wait for more output after the exit of a program. Some servers never
/// close the channel.
const EXIT_SILENCE: Duration = Duration::from_secs(3);

/// What the server has said about the end of the program.
#[derive(Default)]
pub(crate) struct Exit {
    pub(crate) status: Option<u32>,
    /// When the program ended or the last output after that came.
    quiet_since: Option<Instant>,
}

impl Exit {
    pub(crate) fn note(&mut self, message: &ChannelMsg) {
        match message {
            ChannelMsg::ExitStatus { exit_status } => self.status = Some(*exit_status),
            ChannelMsg::ExitSignal { .. } => {}
            _ => return,
        }
        self.quiet_since.get_or_insert_with(Instant::now);
    }

    pub(crate) fn output_came(&mut self) {
        if let Some(since) = &mut self.quiet_since {
            *since = Instant::now();
        }
    }

    pub(crate) fn has_come(&self) -> bool {
        self.quiet_since.is_some()
    }

    /// The next message, or nothing if the channel is gone or quiet for too long.
    pub(crate) async fn next(&self, reader: &mut ChannelReadHalf) -> Option<ChannelMsg> {
        match self.quiet_since {
            Some(since) => timeout_at(since + EXIT_SILENCE, reader.wait())
                .await
                .unwrap_or(None),
            None => reader.wait().await,
        }
    }
}
