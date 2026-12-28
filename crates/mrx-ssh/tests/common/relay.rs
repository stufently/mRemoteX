//! A way to the fixture that the test controls, and what the server logs about it.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::copy_bidirectional;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, oneshot};
use tokio::time::{sleep, timeout};

use super::{PATIENCE, env};

/// Forwards one connection to the fixture. The port on its far side names this
/// connection in the log of the server.
pub struct Relay {
    pub port: u16,
    far_port: oneshot::Receiver<u16>,
    mute: Arc<Notify>,
    cut: Arc<Notify>,
}

impl Relay {
    pub async fn start(server_port: u16) -> Self {
        let server = env("MRX_FIXTURE_HOST");
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let (sender, far_port) = oneshot::channel();
        let mute = Arc::new(Notify::new());
        let muted = mute.clone();
        let cut = Arc::new(Notify::new());
        let is_cut = cut.clone();
        tokio::spawn(async move {
            let (mut near, _) = listener.accept().await.unwrap();
            let mut far = TcpStream::connect((server, server_port)).await.unwrap();
            let _ = sender.send(far.local_addr().unwrap().port());
            tokio::select! {
                _ = copy_bidirectional(&mut near, &mut far) => {}
                () = muted.notified() => std::future::pending().await,
                () = is_cut.notified() => {}
            }
        });
        Self {
            port,
            far_port,
            mute,
            cut,
        }
    }

    /// Has anybody connected?
    pub fn is_used(&self) -> bool {
        !self.far_port.is_empty()
    }

    /// From now on no byte gets through, and both connections stay open.
    pub fn go_mute(&self) {
        self.mute.notify_one();
    }

    /// Both connections break.
    pub fn cut(&self) {
        self.cut.notify_one();
    }

    pub async fn log(self, server_port: u16) -> ServerLog {
        ServerLog {
            path: PathBuf::from(env("MRX_FIXTURE_LOGS")).join(format!("{server_port}.log")),
            client_port: self.far_port.await.unwrap().to_string(),
        }
    }
}

pub struct ServerLog {
    path: PathBuf,
    client_port: String,
}

impl ServerLog {
    fn lines(&self) -> Vec<String> {
        let log = std::fs::read_to_string(&self.path).expect("the server log");
        log.lines()
            .filter(|line| {
                let words: Vec<_> = line.split_whitespace().collect();
                words
                    .windows(2)
                    .any(|pair| pair == ["port", &self.client_port])
            })
            .map(str::to_owned)
            .collect()
    }

    pub async fn wait_for(&self, starts: &[&str]) {
        let found = async {
            while !self
                .lines()
                .iter()
                .any(|line| starts.iter().any(|start| line.starts_with(start)))
            {
                sleep(Duration::from_millis(50)).await;
            }
        };
        timeout(PATIENCE, found)
            .await
            .expect("a line in the server log");
    }

    /// After this the server writes nothing more about the connection.
    pub async fn wait_for_end(&self) {
        self.wait_for(&["Connection closed", "Connection reset", "Disconnected"])
            .await;
    }

    pub fn login_attempts(&self) -> Vec<String> {
        let mut lines = self.lines();
        lines.retain(|line| line.starts_with("Failed") || line.starts_with("Accepted"));
        lines
    }
}
