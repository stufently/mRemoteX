//! A disk that does not answer.

use tokio::task::spawn_blocking;
use tokio::time::{sleep, timeout};

use super::*;

const KEY: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGpnSqGzP4EPyUDUUowHRP8st1P1BC/dpHI+wYwZiXo+";
const PATIENCE: Duration = Duration::from_secs(10);

/// In a task of its own, so that the test sees when it hangs.
async fn check(port: u16, keys: &Arc<HostKeyStore>) -> Result<(), SshError> {
    let connector = connector(port, keys);
    let key = PublicKey::from_openssh(KEY).unwrap();
    let task = tokio::spawn(async move { connector.check(&key).await });
    timeout(PATIENCE, task).await.expect("it hangs").unwrap()
}

fn is_trusted(port: u16, keys: &HostKeyStore) -> bool {
    let key = PublicKey::from_openssh(KEY).unwrap();
    keys.check(&HostId::new("web-01", port), &key) == HostKeyStatus::Trusted
}

#[test]
fn a_save_that_hangs_holds_up_no_other_tab() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let (file, keys) = new_store();
    runtime.block_on(async {
        check(1, &keys).await.unwrap();
        let go_on = file.next_hangs();

        for port in 2..=4 {
            match check(port, &keys).await {
                Err(SshError::HostKeyNotSaved(reason)) => {
                    assert!(reason.contains("in time"), "{reason}");
                }
                result => panic!("{port}: {result:?}"),
            }
            // A known host needs no disk.
            check(1, &keys).await.unwrap();
            assert!(!is_trusted(port, &keys), "{port} is not saved yet");
        }
        let other_work = timeout(PATIENCE, spawn_blocking(|| ())).await;
        other_work.expect("more than one thread hangs").unwrap();

        // The disk is back, and the first save goes on.
        go_on.send(()).unwrap();
        let saved = async {
            while !is_trusted(2, &keys) {
                sleep(Duration::from_millis(5)).await;
            }
        };
        timeout(PATIENCE, saved).await.expect("a late success");
        let next_start = HostKeyStore::new(file.content(), file.clone()).unwrap();
        for port in 1..=4 {
            // The others gave up before their turn.
            assert_eq!(is_trusted(port, &keys), port <= 2, "{port}");
            assert_eq!(is_trusted(port, &next_start), port <= 2, "{port}");
        }
        check(5, &keys).await.unwrap();
        assert!(is_trusted(5, &keys));
    });
}
