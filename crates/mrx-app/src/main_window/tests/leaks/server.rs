//! An SSH server that lets one password in, or nobody.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use russh::keys::key::safe_rng;
use russh::keys::{Algorithm, PrivateKey};
use russh::server::{Config, run_stream};
use tokio::net::TcpListener;
use tokio::runtime::Runtime;

use super::SECRET;
use super::connection::Connection;

pub struct Server {
    pub port: u16,
    received: Arc<Mutex<Vec<String>>>,
    _runtime: Runtime,
}

impl Server {
    /// Takes the secret, or nothing.
    pub fn start(lets_in: bool) -> Self {
        Self::with(lets_in.then_some(SECRET))
    }

    pub fn taking(password: &'static str) -> Self {
        Self::with(Some(password))
    }

    fn with(right: Option<&'static str>) -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let mut config = Config::default();
        config.keys = vec![PrivateKey::random(&mut safe_rng(), Algorithm::Ed25519).unwrap()];
        config.auth_rejection_time = Duration::ZERO;
        let config = Arc::new(config);
        let received = Arc::<Mutex<Vec<String>>>::default();
        let connection = Connection::new(right, received.clone());
        let listener = runtime.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
        let port = listener.local_addr().unwrap().port();
        runtime.spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let (config, connection) = (config.clone(), connection.clone());
                tokio::spawn(async move {
                    // A client that leaves early is no concern of the server.
                    if let Ok(session) = run_stream(config, stream, connection).await {
                        let _ = session.await;
                    }
                });
            }
        });
        Self {
            port,
            received,
            _runtime: runtime,
        }
    }

    /// How many passwords have come since the last time. All of them must be the right one:
    /// without it there is nothing that could leak.
    pub fn received(&self) -> usize {
        let received = self.passwords();
        assert!(received.iter().all(|password| password == SECRET));
        received.len()
    }

    /// Those since the last time.
    pub fn passwords(&self) -> Vec<String> {
        std::mem::take(&mut *self.received.lock().unwrap())
    }
}
