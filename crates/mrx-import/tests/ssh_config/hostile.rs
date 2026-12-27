//! Paths that must not be opened: somebody else can have written the file.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use mrx_import::{NoteKind, SshConfigError, read_ssh_config};

use crate::sample::{Home, names, servers};

/// What comes back in time. A pipe or a device would never end.
fn in_time<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || sender.send(work()));
    receiver.recv_timeout(Duration::from_secs(20)).unwrap()
}

fn refused(home: Home, path: &str) {
    let text = format!("Include {path}\nHost web");
    let contents = in_time(move || home.read(text));
    assert_eq!(servers(&contents), ["web"], "{path}");
    assert_eq!(names(&contents, &NoteKind::BadInclude).len(), 1, "{path}");
}

#[test]
fn network_is_left_alone() {
    for path in [
        r"\\\\server\share\x",
        "//server/share/x",
        r"/\server/share/*",
        r"\\\\?\UNC\server\share\x",
        r"\\\\.\pipe\x",
        "/${APPDATA}/x",
    ] {
        refused(Home::new(), path);
    }
}

#[test]
fn only_files_are_opened() {
    let home = Home::new();
    home.write("folder/x", "");
    refused(home, "folder");
    let home = Home::new();
    let folder = home.path().to_owned();
    let error = in_time(move || read_ssh_config(&folder, &home.machine()).err());
    assert_eq!(error, Some(SshConfigError::Unreadable));
}

#[cfg(unix)]
#[test]
fn pipes_devices_and_circles_are_not_opened() {
    use std::os::unix::fs::symlink;
    use std::process::Command;

    let pipe = |home: &Home| {
        let made = Command::new("mkfifo").arg(home.ssh("pipe")).status();
        assert!(made.unwrap().success());
    };
    let home = Home::new();
    pipe(&home);
    refused(home, "pipe");
    let home = Home::new();
    pipe(&home);
    let error = in_time(move || read_ssh_config(&home.ssh("pipe"), &home.machine()).err());
    assert_eq!(error, Some(SshConfigError::Unreadable));

    refused(Home::new(), "/dev/zero");
    let home = Home::new();
    symlink(home.ssh("b"), home.ssh("a")).unwrap();
    symlink(home.ssh("a"), home.ssh("b")).unwrap();
    refused(home, "a");
}

#[cfg(windows)]
#[test]
fn devices_are_not_opened() {
    for path in ["CON", "nul", "COM1", "C:/x/con.txt"] {
        refused(Home::new(), path);
    }
}

#[test]
fn unknown_parts_of_a_path_are_told() {
    for path in ["%h.conf", "${SECRET_TOKEN}", "~other/x", "[ab].conf"] {
        refused(Home::new(), path);
    }
}

#[test]
fn patterns_do_not_search_the_whole_disk() {
    let home = Home::new();
    for number in 0..101 {
        home.write(&format!("many/{number}"), "");
    }
    home.write("one/x", "Host never");
    let text = format!(
        "{}Include one/*\nHost web",
        "Include many/*.none\n".repeat(99)
    );
    let contents = home.read(text);
    assert_eq!(servers(&contents), ["web"]);
    assert_eq!(
        names(&contents, &NoteKind::BadInclude).last(),
        Some(&"one/*")
    );
}
