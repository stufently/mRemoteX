use super::*;
use std::path::Path;
use std::process::{Child, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use std::{env, process};

const HELD: &str = "MRX_TEST_HELD_FOLDER";
const LIMIT: Duration = Duration::from_secs(60);

/// Another process with the folder open. It dies with the test.
struct Holder(Child);

impl Drop for Holder {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Not a test of its own: `second_open_is_refused` starts it in another process.
#[test]
fn hold_the_folder() {
    let Some(dir) = env::var_os(HELD) else {
        return;
    };
    let dir = Path::new(&dir);
    let _store = open(&dir.join("data"));
    fs::write(dir.join("ready"), "").unwrap();
    thread::sleep(LIMIT);
}

fn in_use(dir: &Path) -> Option<u32> {
    match mrx_store::open(dir, home()) {
        Err(OpenError::InUse { pid }) => pid,
        Err(error) => panic!("{error}"),
        Ok(_) => panic!("two programs have the folder"),
    }
}

#[test]
fn second_open_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let mut command = process::Command::new(env::current_exe().unwrap());
    command.args(["--exact", "lock::hold_the_folder"]);
    command.env(HELD, dir.path()).stdout(Stdio::null());
    let mut holder = Holder(command.spawn().unwrap());
    let start = Instant::now();
    while !dir.path().join("ready").exists() {
        assert!(holder.0.try_wait().unwrap().is_none(), "it did not start");
        assert!(start.elapsed() < LIMIT);
        thread::sleep(Duration::from_millis(10));
    }
    let data = dir.path().join("data");
    assert_eq!(in_use(&data), Some(holder.0.id()));

    // Killed, so nothing is cleaned up. Windows can need a moment to end the lock.
    holder.0.kill().unwrap();
    holder.0.wait().unwrap();
    let start = Instant::now();
    while let Err(error) = mrx_store::open(&data, home()) {
        assert!(matches!(error, OpenError::InUse { .. }), "{error}");
        assert!(start.elapsed() < LIMIT);
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn recovery_keeps_the_folder_locked() {
    let (dir, _) = folder();
    for name in ["connections.json", "session.json"] {
        fs::write(dir.path().join(name), "{").unwrap();
    }
    let own = Some(process::id());
    let first = recovery(mrx_store::open(dir.path(), home()).unwrap());
    assert_eq!(in_use(dir.path()), own);
    let second = recovery(first.use_previous_copy().unwrap());
    assert_eq!(in_use(dir.path()), own);
    let (store, ..) = ready(second.set_aside().unwrap());
    assert_eq!(in_use(dir.path()), own);
    drop(store);
    open(dir.path());
}

/// The number is only a hint: without it the folder is still in use.
#[test]
fn a_broken_pid_file_changes_nothing() {
    let (dir, _) = folder();
    let (_store, ..) = open(dir.path());
    fs::write(dir.path().join("instance.pid"), "x").unwrap();
    assert_eq!(in_use(dir.path()), None);
    fs::remove_file(dir.path().join("instance.pid")).unwrap();
    assert_eq!(in_use(dir.path()), None);
}
