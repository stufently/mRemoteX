//! What happens when the server stops taking input. The server runs in the test,
//! so it is certain that its window is full.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::flood::{FloodSession, OnOutput};
use common::{PATIENCE, request};
use mrx_ssh::AuthMethod;
use russh::keys::key::safe_rng;
use russh::keys::{Algorithm, PrivateKey};
use russh::server::{Auth, ChannelOpenHandle, Config, Handler, Msg, Session};
use russh::{Channel, ChannelId, ChannelMsg};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch};
use tokio::time::{sleep, timeout};

const WINDOW: usize = 1024;

struct Server {
    channel: mpsc::UnboundedSender<Channel<Msg>>,
    received: watch::Sender<usize>,
}

impl Handler for Server {
    type Error = russh::Error;

    async fn auth_none(&mut self, _: &str) -> Result<Auth, Self::Error> {
        Ok(Auth::Accept)
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        reply: ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        let _ = self.channel.send(channel);
        reply.accept().await;
        Ok(())
    }

    async fn pty_request(
        &mut self,
        channel: ChannelId,
        _: &str,
        _: u32,
        _: u32,
        _: u32,
        _: u32,
        _: &[(russh::Pty, u32)],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.channel_success(channel)
    }

    async fn shell_request(
        &mut self,
        channel: ChannelId,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.channel_success(channel)
    }

    async fn data(
        &mut self,
        _: ChannelId,
        data: &[u8],
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        self.received.send_modify(|bytes| *bytes += data.len());
        Ok(())
    }
}

/// The server's side of a session. The window opens again only when the test
/// reads from the channel.
struct FarSide {
    channel: Channel<Msg>,
    received: watch::Receiver<usize>,
}

impl FarSide {
    async fn wait_for_full_window(&mut self) {
        let full = self.received.wait_for(|bytes| *bytes >= WINDOW);
        timeout(PATIENCE, full)
            .await
            .expect("the window fills up")
            .unwrap();
        sleep(Duration::from_millis(200)).await;
        assert_eq!(*self.received.borrow(), WINDOW, "the window is not full");
    }

    async fn read(&mut self, len: usize) -> Vec<u8> {
        let mut all = Vec::new();
        while all.len() < len {
            match timeout(PATIENCE, self.channel.wait()).await {
                Ok(Some(ChannelMsg::Data { data })) => all.extend_from_slice(&data),
                Ok(Some(_)) => {}
                other => panic!("{other:?} after {} bytes", all.len()),
            }
        }
        all
    }
}

async fn start(on_output: OnOutput) -> (FloodSession, FarSide) {
    let (channel, mut channels) = mpsc::unbounded_channel();
    let (sender, received) = watch::channel(0);
    let server = Server {
        channel,
        received: sender,
    };
    let mut config = Config::default();
    config.keys = vec![PrivateKey::random(&mut safe_rng(), Algorithm::Ed25519).unwrap()];
    config.window_size = WINDOW as u32;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        // The client may leave first.
        if let Ok(session) = russh::server::run_stream(Arc::new(config), stream, server).await {
            let _ = session.await;
        }
    });
    let request = request("127.0.0.1", port, AuthMethod::Password(Some("any".into())));
    let session = FloodSession::start(request, on_output).await;
    let channel = channels.recv().await.unwrap();
    (session, FarSide { channel, received })
}

#[tokio::test(flavor = "multi_thread")]
async fn close_does_not_wait_for_a_write() {
    let (session, mut far) = start(Box::new(|_| Vec::new())).await;
    session.handle.send(vec![b'x'; WINDOW + 1]);
    far.wait_for_full_window().await;
    let took = session.close().await;
    assert!(took < Duration::from_secs(1), "close() took {took:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn input_goes_before_queued_replies() {
    let first = vec![b'r'; WINDOW + 1];
    let reply = first.clone();
    let (session, mut far) = start(Box::new(move |bytes| match bytes {
        b"1" => reply.clone(),
        b"2" => b"reply".to_vec(),
        _ => Vec::new(),
    }))
    .await;

    // The first reply is on its way and must stay whole. The second one waits.
    far.channel.data(&b"1"[..]).await.unwrap();
    session.wait_for("1", PATIENCE).await;
    far.wait_for_full_window().await;
    far.channel.data(&b"2"[..]).await.unwrap();
    session.wait_for("12", PATIENCE).await;
    // Once this is shown, the reply to the text before it is in the queue.
    far.channel.data(&b"3"[..]).await.unwrap();
    session.wait_for("123", PATIENCE).await;
    session.handle.send(b"input".to_vec());

    let expected = [&first[..], b"input", b"reply"].concat();
    let received = far.read(expected.len()).await;
    assert_eq!(
        String::from_utf8_lossy(&received),
        String::from_utf8_lossy(&expected)
    );
}
