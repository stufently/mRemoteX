//! A server with another key than before, with a real sshd.

mod common;

use std::sync::Arc;

use common::{KEYS_AND_PASSWORD, MemoryFile, TestSession, TrustAll, env, password, to_fixture};
use mrx_core::HostRecord;
use mrx_ssh::{HostId, HostKeyStore, SessionEvent, SshError};

/// Not the key of the server. Made by ssh-keygen for the tests.
const FORMER_KEY: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGpnSqGzP4EPyUDUUowHRP8st1P1BC/dpHI+wYwZiXo+";

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn replaced_key_connects_without_a_restart() {
    let host = HostId::new(&env("MRX_FIXTURE_HOST"), KEYS_AND_PASSWORD);
    let former = HostRecord {
        host: host.host().to_owned(),
        port: host.port(),
        key: FORMER_KEY.to_owned(),
    };
    let file = Arc::new(MemoryFile::default());
    let keys = Arc::new(HostKeyStore::new(vec![former], file.clone()).unwrap());
    let start = || {
        let request = to_fixture(KEYS_AND_PASSWORD, password());
        TestSession::start(request, keys.clone(), Arc::new(TrustAll))
    };

    let (old, new) = match start().end().await {
        SessionEvent::Failed(SshError::HostKeyChanged { old, new }) => (old, new),
        event => panic!("{event:?}"),
    };
    assert_eq!(file.saves(), 0);
    keys.replace(&host, &old, &new).unwrap();

    let mut session = start();
    session.connected().await;
    session.run("echo o''k", "ok").await;
    assert_eq!(file.saves(), 1, "there was no question");
}
