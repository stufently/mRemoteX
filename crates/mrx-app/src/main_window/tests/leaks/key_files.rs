//! Key files that no login can use. A comment in them can be a password, and so can everything that
//! somebody has taken for a key.

use std::sync::Arc;
use std::sync::mpsc::channel;

use mrx_ssh::{AuthMethod, Begin, ConnectRequest, HostKeyStore, PtySize, Timeouts, spawn_session};
use tokio::runtime::Handle;

use super::sessions::{Sink, User, wait_for_the_end};
use super::{SECRET, tell};

pub fn run(runtime: &Handle, keys: &Arc<HostKeyStore>) {
    let dir = tempfile::tempdir().unwrap();
    for (number, text) in [
        format!("ssh-ed25519 AAAAC3Nz {SECRET}"),
        format!("-----BEGIN EC PRIVATE KEY-----\nProc-Type: 4,ENCRYPTED\n{SECRET}\n"),
        SECRET.to_owned(),
    ]
    .into_iter()
    .enumerate()
    {
        let path = dir.path().join(number.to_string());
        std::fs::write(&path, text).unwrap();
        let request = ConnectRequest {
            host: "127.0.0.1".to_owned(),
            // Nobody gets so far.
            port: 9,
            user: "admin".to_owned(),
            auth: AuthMethod::KeyFiles {
                paths: vec![path],
                passphrase: Some(SECRET.into()),
            },
            size: PtySize { cols: 80, rows: 24 },
            timeouts: Timeouts::default(),
            keepalive: None,
            begin: Begin::Shell,
        };
        let (steps, events) = channel();
        let breaks = false;
        let sink = Box::new(Sink { breaks, steps });
        let (key, login) = (Arc::new(User), Arc::new(User));
        let _session = spawn_session(runtime, request, keys.clone(), key, login, sink);
        wait_for_the_end(&events);
        tell("key file", number);
    }
}
