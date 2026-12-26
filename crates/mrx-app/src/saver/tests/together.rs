//! The tree and the keys are saved by different parts of the program, into one vault.

use mrx_core::{Command, LoginChange};
use mrx_ssh::{HostId, HostKeyStatus, HostKeyStore, fingerprint};
use mrx_store::Kdf;
use russh::keys::PublicKey;

use super::*;

// Throwaway keys made by ssh-keygen for the tests.
const OLD: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGpnSqGzP4EPyUDUUowHRP8st1P1BC/dpHI+wYwZiXo+";
const NEW: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJAckPazMzT6hc299XPKLXOStNomSMtsT42VyFAsb3NX";
const MASTER: &str = "correct horse battery";

fn key(openssh: &str) -> PublicKey {
    PublicKey::from_openssh(openssh).unwrap()
}

/// A folder with a master password that knows the server `b`.
fn with_password(dir: &Path) -> Result<Opened, OpenError> {
    let Opened::Ready(mut store, mut document, _) = open(dir)? else {
        panic!("a new folder");
    };
    document.known_hosts = vec![HostRecord {
        host: "b".into(),
        port: 22,
        key: OLD.into(),
    }];
    let known = Part::KnownHosts(document.known_hosts.clone());
    store.save(known).unwrap();
    let set = store.set_master_password_with(&MASTER.into(), &[], Kdf::MIN);
    assert!(set.is_ok());
    Ok(Opened::Ready(store, document, Vec::new()))
}

#[test]
fn tree_save_keeps_a_key_trusted_meanwhile() {
    for tree_first in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().to_owned();
        let started = start(dir.path(), move || with_password(&path));
        let (saver, end) = (started.saver, started.end);
        let Found::Open(data) = started.first.blocking_recv().unwrap().found else {
            panic!("it is not open");
        };
        let document = data.document;
        let (a, b) = (HostId::new("a", 22), HostId::new("b", 22));
        let known = document.known_hosts.clone();
        let keys = HostKeyStore::new(known, Arc::new(saver.clone())).unwrap();

        // The window has taken the tree before the keys change.
        let mut edited = document;
        let add = Command::AddServer {
            parent: None,
            name: "new".into(),
            host: "a".into(),
        };
        edited.apply(add, LoginChange::Refuse).unwrap();
        let tree = Part::Connections {
            tree: edited.tree,
            secrets: edited.secrets,
        };
        let change_keys = || {
            keys.trust(&a, &key(OLD)).unwrap();
            keys.check(&b, &key(NEW));
            let (old, new) = (fingerprint(&key(OLD)), fingerprint(&key(NEW)));
            keys.replace(&b, &old, &new).unwrap();
        };
        if tree_first {
            assert!(saver.save(tree).blocking_recv().unwrap().is_ok());
            change_keys();
        } else {
            change_keys();
            assert!(saver.save(tree).blocking_recv().unwrap().is_ok());
        }
        assert_eq!(end.finish(LONG), End::Done);

        let Ok(Opened::Locked(locked)) = open(dir.path()) else {
            panic!("there is a master password");
        };
        let (_, saved, _) = locked.unlock(&MASTER.into()).ok().unwrap();
        assert_eq!(saved.tree.find("new").len(), 1, "tree first: {tree_first}");
        let next_start = HostKeyStore::new(saved.known_hosts, Arc::new(saver)).unwrap();
        assert_eq!(next_start.check(&a, &key(OLD)), HostKeyStatus::Trusted);
        assert_eq!(next_start.check(&b, &key(NEW)), HostKeyStatus::Trusted);
    }
}
