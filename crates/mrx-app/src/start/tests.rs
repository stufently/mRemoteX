use std::cell::Cell;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::mpsc::channel;

use mrx_ssh::{HostId, HostKeyStatus, HostKeyStore};
use mrx_store::NoProtector;
use russh::keys::PublicKey;

use super::*;
use crate::saver::End;

const LONG: Duration = Duration::from_secs(20);
// A throwaway key made by ssh-keygen for the tests.
const KEY: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGpnSqGzP4EPyUDUUowHRP8st1P1BC/dpHI+wYwZiXo+";

fn runtime() -> Runtime {
    let mut builder = tokio::runtime::Builder::new_current_thread();
    builder.enable_all().build().unwrap()
}

/// All but the lock: Windows does not let anybody read it.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let entries = fs::read_dir(dir).unwrap().map(|entry| entry.unwrap());
    let names = entries.map(|entry| entry.file_name().into_string().unwrap());
    let data = names.filter(|name| !name.starts_with("instance."));
    data.map(|name| (name.clone(), fs::read(dir.join(name)).unwrap()))
        .collect()
}

fn no_error(text: &str) {
    panic!("{text}");
}

fn prototype(key: &str) -> String {
    format!(r#"{{"version":1,"hosts":[{{"host":"web-01","port":22,"key":"{key}"}}]}}"#)
}

/// The host keys as the window gets them.
fn keys(start: Start) -> HostKeyStore {
    let First::Known(Step {
        found: Found::Open(data),
        ..
    }) = start.first
    else {
        panic!("it is not open");
    };
    let (saver, _) = start.saver.unwrap();
    HostKeyStore::new(data.document.known_hosts, Arc::new(saver)).unwrap()
}

#[test]
fn keys_of_the_prototype_stay_trusted() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("known_hosts.json"), prototype(KEY)).unwrap();
    // The prototype left this next to it.
    fs::write(dir.path().join("known_hosts.json.lock"), "").unwrap();
    let before = files(dir.path());
    let (start, _end) = open(&runtime(), Some(dir.path().into()), no_error).unwrap();
    let keys = keys(start);
    let key = PublicKey::from_openssh(KEY).unwrap();
    let status = keys.check(&HostId::new("web-01", 22), &key);
    assert_eq!(status, HostKeyStatus::Trusted);
    assert_eq!(files(dir.path()), before, "a start writes nothing");
}

#[test]
fn a_new_folder_is_created_and_saves_keys() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("mRemoteX");
    let (start, end) = open(&runtime(), Some(folder.clone()), no_error).unwrap();
    let keys = keys(start);
    let key = PublicKey::from_openssh(KEY).unwrap();
    keys.trust(&HostId::new("web-01", 22), &key).unwrap();
    assert_eq!(end.unwrap().finish(LONG), End::Done);
    let saved = fs::read_to_string(folder.join("known_hosts.json")).unwrap();
    assert!(saved.contains(KEY), "{saved}");
}

#[test]
fn a_folder_in_use_ends_the_program() {
    let dir = tempfile::tempdir().unwrap();
    let _first = mrx_store::open(dir.path(), Arc::new(NoProtector)).unwrap();
    let shown = Cell::new(String::new());
    let opened = open(&runtime(), Some(dir.path().into()), |text| {
        shown.set(text.to_owned());
    });
    // The other copy is this process, which has no window to show.
    assert_eq!(opened.err(), Some(1));
    assert_eq!(shown.take(), strings::DATA_FOLDER_IN_USE);
}

#[test]
fn a_slow_disk_does_not_hold_up_the_window() {
    let dir = tempfile::tempdir().unwrap();
    let (go_on, wait) = channel();
    let path = dir.path().to_owned();
    let start = start(dir.path(), move || {
        let _ = wait.recv();
        mrx_store::open(&path, Arc::new(NoProtector))
    });
    let runtime = runtime();
    let start = wait_for(&runtime, start);
    assert_eq!(start.folder, dir.path());
    let First::Reading(first) = start.first else {
        panic!("it cannot be open yet");
    };
    go_on.send(()).unwrap();
    let step = runtime.block_on(first).unwrap();
    assert!(matches!(step.found, Found::Open(_)));
}

fn start(
    dir: &Path,
    open: impl FnMut() -> Result<mrx_store::Opened, OpenError> + Send + 'static,
) -> Start {
    Start::new(dir.into(), Folder::new(dir.into(), open))
        .unwrap()
        .0
}

fn wait_for(runtime: &Runtime, start: Start) -> Start {
    wait(runtime, start, Duration::from_millis(50), no_error).unwrap()
}

/// Why the program cannot open the folder.
fn reason(start: Start) -> String {
    match start.first {
        First::Known(Step {
            found: Found::Stopped(error),
            ..
        }) => strings::stopped(&error),
        _ => panic!("it is open"),
    }
}

#[test]
fn a_reading_that_broke_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let broken = start(dir.path(), || panic!("a bug in a test"));
    let text = reason(wait(&runtime(), broken, LONG, no_error).unwrap());
    assert!(text.contains("internal error"), "{text}");
    assert!(!text.contains("a bug in a test"), "{text}");
}

#[test]
fn without_a_folder_nothing_opens() {
    let (start, end) = open(&runtime(), None, no_error).unwrap();
    assert!(start.saver.is_none() && end.is_none());
    let text = reason(start);
    assert!(text.contains(strings::NO_APPDATA), "{text}");
}
