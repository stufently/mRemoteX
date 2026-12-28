//! The one way to a new channel.

use russh::Channel;
use russh::client::{Handle, Msg};

use crate::transport::ServerCheck;

/// Opens a session channel, at the second try if need be. sshd frees the place of a closed
/// channel only after all packets that it has read at once: with MaxSessions 1 it refuses a
/// channel that is asked for right behind the end of the last one. Its refusal comes after
/// that, so a second one is meant.
pub(crate) async fn open(server: &Handle<ServerCheck>) -> Result<Channel<Msg>, russh::Error> {
    match server.channel_open_session().await {
        Err(russh::Error::ChannelOpenFailure(_)) => server.channel_open_session().await,
        opened => opened,
    }
}
