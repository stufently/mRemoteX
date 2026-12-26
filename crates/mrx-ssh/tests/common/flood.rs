//! A session with a lot of output. Unlike `TestSession` it does not keep the
//! output: that would hide who uses the memory.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mrx_ssh::{ConnectRequest, NoLogin, SessionEvent, SessionHandle, SessionSink, spawn_session};
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::time::{sleep, timeout};

use super::{PATIENCE, TrustAll, new_store};

/// How much of the last output is kept to search in.
const TAIL: usize = 4096;

#[derive(Default)]
struct Progress {
    bytes: usize,
    tail: Vec<u8>,
}

/// Takes one piece of output, gives the reply of the terminal.
pub type OnOutput = Box<dyn FnMut(&[u8]) -> Vec<u8> + Send>;

struct FloodSink {
    on_output: OnOutput,
    progress: Arc<Mutex<Progress>>,
    events: mpsc::UnboundedSender<SessionEvent>,
}

impl SessionSink for FloodSink {
    fn on_output(&mut self, bytes: &[u8]) -> Vec<u8> {
        assert!(bytes.len() <= 16 * 1024, "{} bytes at once", bytes.len());
        let reply = (self.on_output)(bytes);
        let mut progress = self.progress.lock().unwrap();
        progress.bytes += bytes.len();
        progress.tail.extend_from_slice(bytes);
        let extra = progress.tail.len().saturating_sub(TAIL);
        progress.tail.drain(..extra);
        reply
    }

    fn on_event(&mut self, event: SessionEvent) {
        let _ = self.events.send(event);
    }
}

pub struct FloodSession {
    pub handle: SessionHandle,
    progress: Arc<Mutex<Progress>>,
    events: mpsc::UnboundedReceiver<SessionEvent>,
}

impl FloodSession {
    /// Returns when the shell has started.
    pub async fn start(request: ConnectRequest, on_output: OnOutput) -> Self {
        let (_file, keys) = new_store();
        let progress = Arc::new(Mutex::new(Progress::default()));
        let (sender, events) = mpsc::unbounded_channel();
        let sink = Box::new(FloodSink {
            on_output,
            progress: progress.clone(),
            events: sender,
        });
        let (trust, login) = (Arc::new(TrustAll), Arc::new(NoLogin));
        let handle = spawn_session(&Handle::current(), request, keys, trust, login, sink);
        let mut session = Self {
            handle,
            progress,
            events,
        };
        let event = session.event().await;
        assert!(matches!(event, SessionEvent::Connected), "{event:?}");
        session
    }

    async fn event(&mut self) -> SessionEvent {
        timeout(PATIENCE, self.events.recv())
            .await
            .expect("the session went quiet")
            .expect("an event")
    }

    /// How many bytes the sink has taken.
    pub fn bytes(&self) -> usize {
        self.progress.lock().unwrap().bytes
    }

    fn tail_has(&self, text: &str) -> bool {
        let progress = self.progress.lock().unwrap();
        progress
            .tail
            .windows(text.len())
            .any(|part| part == text.as_bytes())
    }

    /// Waits until the last output has `text`. Gives the time that took.
    pub async fn wait_for(&self, text: &str, limit: Duration) -> Duration {
        let start = Instant::now();
        while !self.tail_has(text) {
            assert!(start.elapsed() < limit, "no {text:?} in {limit:?}");
            sleep(Duration::from_millis(5)).await;
        }
        start.elapsed()
    }

    /// Closes the session. Gives the time until its last event.
    pub async fn close(mut self) -> Duration {
        let start = Instant::now();
        self.handle.close();
        let event = self.event().await;
        assert!(
            matches!(event, SessionEvent::Closed { exit_status: None }),
            "{event:?}"
        );
        start.elapsed()
    }
}
