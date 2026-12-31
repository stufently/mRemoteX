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
    log: PathBuf,
    far: oneshot::Receiver<Far>,
    mute: Arc<Notify>,
    cut: Arc<Notify>,
}

/// Where the lines about the connection are in the log of the server.
struct Far {
    port: u16,
    /// The length of the log before the connection. An earlier one can have had the same port.
    log_start: u64,
}

impl Relay {
    pub async fn start(server_port: u16) -> Self {
        let log = PathBuf::from(env("MRX_FIXTURE_LOGS")).join(format!("{server_port}.log"));
        Self::to((env("MRX_FIXTURE_HOST"), server_port), log).await
    }

    /// To a server that writes this log.
    pub async fn to(server: (String, u16), log: PathBuf) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let (sender, far) = oneshot::channel();
        let server_log = log.clone();
        let mute = Arc::new(Notify::new());
        let muted = mute.clone();
        let cut = Arc::new(Notify::new());
        let is_cut = cut.clone();
        tokio::spawn(async move {
            let (mut near, _) = listener.accept().await.unwrap();
            let log_start = std::fs::metadata(server_log).expect("the server log").len();
            let mut far = TcpStream::connect(server).await.unwrap();
            let port = far.local_addr().unwrap().port();
            let _ = sender.send(Far { port, log_start });
            tokio::select! {
                _ = copy_bidirectional(&mut near, &mut far) => {}
                () = muted.notified() => std::future::pending().await,
                () = is_cut.notified() => {}
            }
        });
        Self {
            port,
            log,
            far,
            mute,
            cut,
        }
    }

    /// Has anybody connected?
    pub fn is_used(&self) -> bool {
        !self.far.is_empty()
    }

    /// From now on no byte gets through, and both connections stay open.
    pub fn go_mute(&self) {
        self.mute.notify_one();
    }

    /// Both connections break.
    pub fn cut(&self) {
        self.cut.notify_one();
    }

    pub async fn log(self) -> ServerLog {
        let far = self.far.await.unwrap();
        ServerLog {
            path: self.log,
            start: far.log_start.try_into().unwrap(),
            client_port: far.port.to_string(),
        }
    }
}

pub struct ServerLog {
    path: PathBuf,
    start: usize,
    client_port: String,
}

impl ServerLog {
    fn lines(&self) -> Vec<String> {
        let log = std::fs::read_to_string(&self.path).expect("the server log");
        log[self.start..]
            .lines()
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
