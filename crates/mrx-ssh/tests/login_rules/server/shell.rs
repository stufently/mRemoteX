//! What the shell of the server does.

use std::time::Duration;

use russh::server::Session;
use russh::{ChannelId, Sig};
use tokio::time::sleep;

use super::{Behavior, SLOW_OUTPUT};

pub fn start(
    behavior: Behavior,
    channel: ChannelId,
    session: &mut Session,
) -> Result<(), russh::Error> {
    // Some servers let the shell write before they confirm it.
    if let Behavior::Drops(text) = behavior {
        session.data(channel, text.as_bytes().to_vec())?;
    }
    if let Behavior::WritesEarly(len) = behavior {
        session.data(channel, vec![b'e'; len])?;
        session.channel_success(channel)?;
        session.data(channel, &b" late"[..])?;
        return session.close(channel);
    }
    if let Behavior::EndsEarly(text, status) = behavior {
        session.data(channel, text.as_bytes().to_vec())?;
        match status {
            Some(status) => session.exit_status_request(channel, status)?,
            None => session.exit_signal_request(channel, Sig::KILL, false, "", "")?,
        }
        return session.channel_success(channel);
    }
    session.channel_success(channel)?;
    if let Behavior::StatusThenNoise = behavior {
        session.exit_status_request(channel, 7)?;
        let handle = session.handle();
        tokio::spawn(async move {
            while handle.xon_xoff_request(channel, true).await.is_ok() {
                sleep(Duration::from_millis(500)).await;
            }
        });
        return Ok(());
    }
    if let Behavior::StatusFirst(text) = behavior {
        session.exit_status_request(channel, 7)?;
        session.data(channel, text.as_bytes().to_vec())?;
        return session.close(channel);
    }
    if let Behavior::StatusWithoutClose(texts) = behavior {
        session.exit_status_request(channel, 7)?;
        let handle = session.handle();
        tokio::spawn(async move {
            for text in texts {
                sleep(SLOW_OUTPUT).await;
                let _ = handle.data(channel, text.as_bytes().to_vec()).await;
            }
        });
        return Ok(());
    }
    if let Behavior::SignalWithoutClose = behavior {
        return session.exit_signal_request(channel, Sig::KILL, false, "", "");
    }
    session.disconnect(russh::Disconnect::ByApplication, "", "")
}
