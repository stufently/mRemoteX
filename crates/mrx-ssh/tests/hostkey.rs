//! The host key store: what it trusts, what it refuses and what it survives.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Barrier;
use std::thread;
use std::time::{Duration, Instant};

use mrx_ssh::{HostId, HostKeyError, HostKeyStatus, HostKeyStore, fingerprint};
use russh::keys::PublicKey;
use tempfile::TempDir;

// Throwaway keys made by ssh-keygen, with the fingerprints from "ssh-keygen -l".
const ED25519: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGpnSqGzP4EPyUDUUowHRP8st1P1BC/dpHI+wYwZiXo+";
const ED25519_FINGERPRINT: &str = "SHA256:BNQLdgjpxpXe/WE93DdGoWhC29X1bTL4rw4/LtcxBHQ";
const OTHER_ED25519: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJAckPazMzT6hc299XPKLXOStNomSMtsT42VyFAsb3NX";
const OTHER_ED25519_FINGERPRINT: &str = "SHA256:tvmHsRDeTdbHtXiijwPwB+3g1TjRQQCjjG1PobrQ9O8";
const RSA: &str = "ssh-rsa AAAAB3NzaC1yc2EAAAADAQABAAABAQDF8yfF+kcldHJWFMahMzC08qCnzVR2zXDTqwyIDWx4qj34UEX+5CNNzsf2VGOyhzJ66jQvoXi8W+5zi+kEqb9KvRrW1pMjSofio9M0o5L18Mmy661LRk4nigGkQsm2/89q3Wpjd9XShh2KiqbozPPBKWvvsYGtBoo/Jcnl19Ka/Lcx/ohdZRxrZMoJO4Wl+ZEYz03FeN0ZC9fk7TrD5Fem8uYaKyWnjdYye0U/nIQj0UsSS0qVuymuWpRrRTv/ki7vjXQUYcLvXHvZWmErbvuIBhcRJP93h0iFIzmdiuEKMF+NnmkagTRt2I4M6g4txsbo0x/6gJ95/DIFGHp1Ii/9";
const RSA_FINGERPRINT: &str = "SHA256:NwooignNQmo6oFBGLmS1TnV8Fpbmnk/cqcINkC6/GK8";
const ECDSA: &str = "ecdsa-sha2-nistp256 AAAAE2VjZHNhLXNoYTItbmlzdHAyNTYAAAAIbmlzdHAyNTYAAABBBOm09rb3nKgWJloNPRKpA8/qgl8DNSk9HxtMJnxACWS8OPATFrXJAiyRBAEE38Oq27AF5+5hsXebncy2T51lTgs=";
const ECDSA_FINGERPRINT: &str = "SHA256:q0L8uyA3XxVcVa/mkJW2enFCOzf8bAn8+cYJNXLSHrc";

fn key(openssh: &str) -> PublicKey {
    PublicKey::from_openssh(openssh).expect("test key")
}

fn web() -> HostId {
    HostId::new("web-01", 22)
}

fn changed(old_fingerprint: &str) -> HostKeyStatus {
    HostKeyStatus::Changed {
        old_fingerprint: old_fingerprint.to_owned(),
    }
}

/// An own directory for each test and the path of a store that is not there yet.
fn store_path() -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("temporary directory");
    let path = dir.path().join("host_keys.json");
    (dir, path)
}

fn open(path: &Path) -> HostKeyStore {
    HostKeyStore::open(path.to_owned()).expect("the store opens")
}

#[test]
fn unknown_then_trusted_after_reopen() {
    let (_dir, path) = store_path();
    let store = open(&path);
    assert_eq!(store.check(&web(), &key(ED25519)), HostKeyStatus::Unknown);

    store.trust(&web(), &key(ED25519)).unwrap();
    assert_eq!(store.check(&web(), &key(ED25519)), HostKeyStatus::Trusted);
    assert_eq!(
        open(&path).check(&web(), &key(ED25519)),
        HostKeyStatus::Trusted
    );
}

#[test]
fn every_key_type_survives_reopen() {
    let (_dir, path) = store_path();
    let store = open(&path);
    let keys = [ED25519, RSA, ECDSA];
    for (port, openssh) in (1..).zip(keys) {
        store
            .trust(&HostId::new("web-01", port), &key(openssh))
            .unwrap();
    }

    let store = open(&path);
    for (port, openssh) in (1..).zip(keys) {
        assert_eq!(
            store.check(&HostId::new("web-01", port), &key(openssh)),
            HostKeyStatus::Trusted
        );
    }
}

#[test]
fn changed_key_is_reported_with_old_fingerprint() {
    let (_dir, path) = store_path();
    let store = open(&path);
    store.trust(&web(), &key(ED25519)).unwrap();

    let expected = changed(ED25519_FINGERPRINT);
    assert_eq!(store.check(&web(), &key(OTHER_ED25519)), expected);
    assert_eq!(open(&path).check(&web(), &key(OTHER_ED25519)), expected);
}

#[test]
fn trust_refuses_to_replace_changed_key() {
    let (_dir, path) = store_path();
    let store = open(&path);
    store.trust(&web(), &key(ED25519)).unwrap();
    let before = fs::read(&path).unwrap();

    let error = store.trust(&web(), &key(OTHER_ED25519)).unwrap_err();
    assert!(
        matches!(&error, HostKeyError::Changed { old_fingerprint } if old_fingerprint == ED25519_FINGERPRINT),
        "{error:?}"
    );
    assert_eq!(
        store.check(&web(), &key(OTHER_ED25519)),
        changed(ED25519_FINGERPRINT)
    );
    assert_eq!(store.check(&web(), &key(ED25519)), HostKeyStatus::Trusted);
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn other_key_type_for_known_host_is_changed() {
    let (_dir, path) = store_path();
    let store = open(&path);
    store.trust(&web(), &key(ED25519)).unwrap();

    for other in [RSA, ECDSA] {
        assert_eq!(
            store.check(&web(), &key(other)),
            changed(ED25519_FINGERPRINT)
        );
        assert!(store.trust(&web(), &key(other)).is_err());
    }
}

#[test]
fn key_comment_does_not_matter() {
    let (_dir, path) = store_path();
    let store = open(&path);
    store
        .trust(&web(), &key(&format!("{ED25519} some comment")))
        .unwrap();

    assert_eq!(store.check(&web(), &key(ED25519)), HostKeyStatus::Trusted);
    assert!(!fs::read_to_string(&path).unwrap().contains("comment"));
}

#[test]
fn host_case_and_ipv6_brackets_match() {
    let (_dir, path) = store_path();
    let store = open(&path);
    store
        .trust(&HostId::new("Web-01", 22), &key(ED25519))
        .unwrap();
    store.trust(&HostId::new("[::1]", 22), &key(RSA)).unwrap();

    for store in [store, open(&path)] {
        assert_eq!(store.check(&web(), &key(ED25519)), HostKeyStatus::Trusted);
        assert_eq!(
            store.check(&HostId::new("::1", 22), &key(RSA)),
            HostKeyStatus::Trusted
        );
    }
    assert_eq!(HostId::new("WEB-01", 22), web());
    // The same address, written in full.
    assert_eq!(
        HostId::new("[2001:DB8:0:0:0:0:0:1]", 22),
        HostId::new("2001:db8::1", 22)
    );
}

#[test]
fn same_host_other_port_is_unknown() {
    let (_dir, path) = store_path();
    let store = open(&path);
    store.trust(&web(), &key(ED25519)).unwrap();

    let other_port = HostId::new("web-01", 2222);
    assert_eq!(
        store.check(&other_port, &key(ED25519)),
        HostKeyStatus::Unknown
    );
    store.trust(&other_port, &key(OTHER_ED25519)).unwrap();
    assert_eq!(store.check(&web(), &key(ED25519)), HostKeyStatus::Trusted);
}

#[test]
fn corrupt_file_is_an_error_not_empty() {
    let (_dir, path) = store_path();
    open(&path).trust(&web(), &key(ED25519)).unwrap();
    let good = fs::read_to_string(&path).unwrap();
    let entry = format!(r#"{{"host":"web-01","port":22,"key":"{ED25519}"}}"#);
    let same_host = format!(r#"{{"host":"WEB-01","port":22,"key":"{OTHER_ED25519}"}}"#);

    let damaged = [
        String::new(),
        "{}".to_owned(),
        "null".to_owned(),
        good[..good.len() / 2].to_owned(),
        good.replace("ssh-ed25519 ", "ssh-rsa "),
        good.replace("AAAA", "AAA"),
        good.replace("\"version\": 1", "\"version\": 2"),
        format!(r#"{{"version":1,"hosts":[{entry},{same_host}]}}"#),
        format!(r#"{{"version":1,"hosts":[{entry}],"extra":0}}"#),
    ];
    for text in damaged {
        assert_ne!(text, good, "the damage must change the file");
        fs::write(&path, &text).unwrap();
        assert!(
            matches!(
                HostKeyStore::open(path.clone()),
                Err(HostKeyError::Damaged(_))
            ),
            "accepted: {text}"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
    }
}

#[test]
fn unreadable_file_is_an_error_not_empty() {
    // A directory cannot be read as a file on any system.
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(
        HostKeyStore::open(dir.path().to_owned()),
        Err(HostKeyError::Read(_))
    ));
}

#[cfg(unix)]
#[test]
fn broken_link_is_an_error_not_empty() {
    let (dir, path) = store_path();
    std::os::unix::fs::symlink(dir.path().join("gone.json"), &path).unwrap();
    assert!(matches!(
        HostKeyStore::open(path),
        Err(HostKeyError::Read(_))
    ));
}

#[test]
fn first_save_creates_the_data_directory() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("new").join("host_keys.json");
    open(&path).trust(&web(), &key(ED25519)).unwrap();
    assert_eq!(
        open(&path).check(&web(), &key(ED25519)),
        HostKeyStatus::Trusted
    );
}

/// A rename from the directory for temporary files would fail here: /dev/shm is a
/// file system of its own.
#[cfg(target_os = "linux")]
#[test]
fn store_may_be_on_another_file_system_than_temporary_files() {
    let dir = tempfile::tempdir_in("/dev/shm").unwrap();
    let store = open(&dir.path().join("host_keys.json"));
    store.trust(&web(), &key(ED25519)).unwrap();
}

#[test]
fn save_leaves_no_temporary_files() {
    let (dir, path) = store_path();
    let store = open(&path);
    store.trust(&web(), &key(ED25519)).unwrap();
    store.trust(&HostId::new("web-02", 22), &key(RSA)).unwrap();
    let mut names: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(names, ["host_keys.json", "host_keys.json.lock"]);
}

#[cfg(unix)]
#[test]
fn failed_save_keeps_the_old_entries() {
    use std::os::unix::fs::PermissionsExt;

    let (dir, path) = store_path();
    let store = open(&path);
    store.trust(&web(), &key(ED25519)).unwrap();
    let before = fs::read(&path).unwrap();
    let new_host = HostId::new("web-02", 22);

    // No new file can be created here, so the temporary file fails.
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o500)).unwrap();
    let result = store.trust(&new_host, &key(RSA));
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();

    assert!(matches!(result, Err(HostKeyError::Write(_))), "{result:?}");
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(store.check(&web(), &key(ED25519)), HostKeyStatus::Trusted);
    // Not saved means not trusted.
    assert_eq!(store.check(&new_host, &key(RSA)), HostKeyStatus::Unknown);
}

#[test]
fn trust_does_not_overwrite_a_damaged_file() {
    let (_dir, path) = store_path();
    let store = open(&path);
    store.trust(&web(), &key(ED25519)).unwrap();
    fs::write(&path, "damaged").unwrap();

    let result = store.trust(&HostId::new("web-02", 22), &key(RSA));
    assert!(
        matches!(result, Err(HostKeyError::Damaged(_))),
        "{result:?}"
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), "damaged");
    assert_eq!(store.check(&web(), &key(ED25519)), HostKeyStatus::Trusted);
}

#[test]
fn second_program_window_does_not_lose_entries() {
    let (_dir, path) = store_path();
    let first = open(&path);
    let second = open(&path);
    first.trust(&web(), &key(ED25519)).unwrap();
    second.trust(&HostId::new("web-02", 22), &key(RSA)).unwrap();

    // The second store did not know the first key until it read the file again.
    assert!(matches!(
        open(&path).check(&web(), &key(OTHER_ED25519)),
        HostKeyStatus::Changed { .. }
    ));
    first.trust(&HostId::new("web-03", 22), &key(RSA)).unwrap();
    let error = first
        .trust(&HostId::new("web-02", 22), &key(ECDSA))
        .unwrap_err();
    assert!(matches!(error, HostKeyError::Changed { .. }), "{error:?}");
}

#[test]
fn key_trusted_by_another_window_is_not_replaced() {
    let (_dir, path) = store_path();
    let first = open(&path);
    let second = open(&path);
    first.trust(&web(), &key(ED25519)).unwrap();

    assert!(second.trust(&web(), &key(OTHER_ED25519)).is_err());
    assert_eq!(
        second.check(&web(), &key(OTHER_ED25519)),
        changed(ED25519_FINGERPRINT)
    );
}

#[test]
fn key_replaced_in_the_file_is_not_accepted_by_a_running_store() {
    let (_dir, path) = store_path();
    let store = open(&path);
    store.trust(&web(), &key(ED25519)).unwrap();
    fs::remove_file(&path).unwrap();
    open(&path).trust(&web(), &key(OTHER_ED25519)).unwrap();

    let result = store.trust(&web(), &key(OTHER_ED25519));
    assert!(
        matches!(result, Err(HostKeyError::Changed { .. })),
        "{result:?}"
    );
    assert_eq!(
        store.check(&web(), &key(OTHER_ED25519)),
        changed(ED25519_FINGERPRINT)
    );
}

#[test]
fn key_replaced_in_the_file_does_not_slip_in_with_another_host() {
    let (_dir, path) = store_path();
    let store = open(&path);
    store.trust(&web(), &key(ED25519)).unwrap();
    fs::remove_file(&path).unwrap();
    open(&path).trust(&web(), &key(OTHER_ED25519)).unwrap();
    let before = fs::read(&path).unwrap();

    for (host, openssh) in [("web-02", RSA), ("web-01", ED25519)] {
        let result = store.trust(&HostId::new(host, 22), &key(openssh));
        assert!(matches!(result, Err(HostKeyError::Conflict)), "{result:?}");
        assert_eq!(
            store.check(&web(), &key(OTHER_ED25519)),
            changed(ED25519_FINGERPRINT)
        );
        assert_eq!(store.check(&web(), &key(ED25519)), HostKeyStatus::Trusted);
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}

#[test]
fn tabs_trust_different_hosts_at_once() {
    let (_dir, path) = store_path();
    let store = open(&path);
    let tabs = 8;
    let start = Barrier::new(usize::from(tabs));
    thread::scope(|scope| {
        for port in 1..=tabs {
            let (store, start) = (&store, &start);
            scope.spawn(move || {
                start.wait();
                let host = HostId::new("web-01", port);
                store.trust(&host, &key(ED25519)).unwrap();
            });
        }
    });

    let store = open(&path);
    for port in 1..=tabs {
        assert_eq!(
            store.check(&HostId::new("web-01", port), &key(ED25519)),
            HostKeyStatus::Trusted
        );
    }
}

#[test]
fn only_one_of_two_different_keys_wins() {
    let (_dir, path) = store_path();
    let store = open(&path);
    let start = Barrier::new(2);
    let saved = thread::scope(|scope| {
        let tabs = [ED25519, OTHER_ED25519].map(|openssh| {
            let (store, start) = (&store, &start);
            scope.spawn(move || {
                start.wait();
                store.trust(&web(), &key(openssh)).is_ok()
            })
        });
        tabs.map(|tab| tab.join().unwrap())
    });
    assert_eq!(saved.iter().filter(|ok| **ok).count(), 1, "{saved:?}");
}

/// Two stores of one file are what two running copies of the program have.
#[test]
fn two_programs_cannot_trust_different_keys_of_one_host() {
    for round in 0..50 {
        let (_dir, path) = store_path();
        let start = Barrier::new(2);
        let saved = thread::scope(|scope| {
            let programs = [ED25519, OTHER_ED25519].map(|openssh| {
                let (store, start) = (open(&path), &start);
                scope.spawn(move || {
                    start.wait();
                    store.trust(&web(), &key(openssh)).is_ok()
                })
            });
            programs.map(|program| program.join().unwrap())
        });
        let kept = [ED25519, OTHER_ED25519]
            .map(|openssh| open(&path).check(&web(), &key(openssh)) == HostKeyStatus::Trusted);
        assert_eq!(saved, kept, "round {round}");
        assert_ne!(saved[0], saved[1], "round {round}");
    }
}

#[test]
fn nothing_is_saved_while_another_program_holds_the_lock() {
    let (dir, path) = store_path();
    let store = open(&path);
    store.trust(&web(), &key(ED25519)).unwrap();
    let before = fs::read(&path).unwrap();
    let new_host = HostId::new("web-02", 22);

    let other = File::create(dir.path().join("host_keys.json.lock")).unwrap();
    other.try_lock().unwrap();
    let start = Instant::now();
    let result = store.trust(&new_host, &key(RSA));
    assert!(start.elapsed() < Duration::from_secs(30));
    assert!(matches!(result, Err(HostKeyError::Busy)), "{result:?}");
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(store.check(&new_host, &key(RSA)), HostKeyStatus::Unknown);

    drop(other);
    store.trust(&new_host, &key(RSA)).unwrap();
}

#[test]
fn key_that_cannot_be_read_back_is_refused() {
    // The name has a character that the text form of a key does not allow.
    let mut blob = Vec::new();
    for field in [b"odd_name@example.com".as_slice(), b"key".as_slice()] {
        blob.extend(u32::try_from(field.len()).unwrap().to_be_bytes());
        blob.extend(field);
    }
    let odd = PublicKey::from_bytes(&blob).expect("an opaque key");
    let (_dir, path) = store_path();
    let store = open(&path);
    store.trust(&web(), &key(ED25519)).unwrap();

    let result = store.trust(&HostId::new("web-02", 22), &odd);
    assert!(
        matches!(result, Err(HostKeyError::UnsupportedKey)),
        "{result:?}"
    );
    assert_eq!(
        open(&path).check(&web(), &key(ED25519)),
        HostKeyStatus::Trusted
    );
}

#[test]
fn fingerprint_matches_ssh_keygen() {
    for (openssh, expected) in [
        (ED25519, ED25519_FINGERPRINT),
        (OTHER_ED25519, OTHER_ED25519_FINGERPRINT),
        (RSA, RSA_FINGERPRINT),
        (ECDSA, ECDSA_FINGERPRINT),
    ] {
        assert_eq!(fingerprint(&key(openssh)), expected);
    }
}

#[test]
fn store_can_be_shared_between_tasks() {
    fn shared<T: Send + Sync + 'static>() {}
    shared::<HostKeyStore>();
}
