//! The connection to the server, which can be ended at any time.

use std::future::poll_fn;
use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, ready};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio_util::sync::{CancellationToken, DropGuard, WaitForCancellationFutureOwned};

/// How much may wait here while russh does not read. No honest server sends that much
/// before the login.
const MAX_AHEAD: usize = 64 * 1024;

/// A TCP stream that fails once `end` is cancelled. russh drives the connection
/// in a task of its own, which would otherwise wait for a silent server forever.
pub(super) struct EndingStream {
    incoming: Incoming,
    outgoing: OwnedWriteHalf,
    token: CancellationToken,
    end: Pin<Box<WaitForCancellationFutureOwned>>,
    /// russh drops the stream when it is done with the connection for any reason.
    gone: CancellationToken,
    _gone: DropGuard,
}

impl EndingStream {
    pub(super) fn new(stream: TcpStream, end: &CancellationToken) -> Self {
        let (half, outgoing) = stream.into_split();
        let gone = CancellationToken::new();
        Self {
            incoming: Incoming(Arc::new(Mutex::new(Reader {
                half,
                ahead: Vec::new(),
            }))),
            outgoing,
            token: end.clone(),
            end: Box::pin(end.clone().cancelled_owned()),
            _gone: gone.clone().drop_guard(),
            gone,
        }
    }

    /// Cancelled once the connection is over.
    pub(super) fn gone(&self) -> CancellationToken {
        self.gone.clone()
    }

    pub(super) fn incoming(&self) -> Incoming {
        self.incoming.clone()
    }

    fn check(&mut self, cx: &mut Context<'_>) -> io::Result<()> {
        if self.token.is_cancelled() || self.end.as_mut().poll(cx).is_ready() {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        Ok(())
    }
}

/// The reading side. While russh waits for the answers to a question of the server, it
/// does not read, so it would not notice that the server has left.
#[derive(Clone)]
pub(crate) struct Incoming(Arc<Mutex<Reader>>);

struct Reader {
    half: OwnedReadHalf,
    /// Read by `ended` and not by russh yet.
    ahead: Vec<u8>,
}

impl Incoming {
    fn reader(&self) -> MutexGuard<'_, Reader> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Returns when the server has closed the connection. Only for the time in which russh
    /// does not read: both would wait with the same waker. What comes meanwhile is kept.
    pub(crate) async fn ended(&self) {
        poll_fn(|cx| {
            let mut reader = self.reader();
            while reader.ahead.len() < MAX_AHEAD {
                let mut chunk = [0; 4096];
                let mut chunk = ReadBuf::new(&mut chunk);
                match ready!(Pin::new(&mut reader.half).poll_read(cx, &mut chunk)) {
                    Ok(()) if !chunk.filled().is_empty() => {
                        reader.ahead.extend_from_slice(chunk.filled());
                    }
                    _ => return Poll::Ready(()),
                }
            }
            // Too much to look for the end behind it.
            Poll::Pending
        })
        .await;
    }
}

impl AsyncRead for EndingStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        self.check(cx)?;
        let mut reader = self.incoming.reader();
        if reader.ahead.is_empty() {
            return Pin::new(&mut reader.half).poll_read(cx, buf);
        }
        let len = reader.ahead.len().min(buf.remaining());
        buf.put_slice(&reader.ahead[..len]);
        reader.ahead.drain(..len);
        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for EndingStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        self.check(cx)?;
        Pin::new(&mut self.outgoing).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.check(cx)?;
        Pin::new(&mut self.outgoing).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.outgoing).poll_shutdown(cx)
    }
}
