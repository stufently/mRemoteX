//! Sessions with `/bin/sh`. The tests for Windows are in `windows.rs`.
#![cfg(unix)]

mod common;

use std::fs;
use std::thread;
use std::time::{Duration, Instant};

use common::{OnOutput, TestSession};
use mrx_local::LocalEnd;

const SH: &str = "/bin/sh";

fn sh(script: &str) -> TestSession {
    TestSession::start(SH, &["-c", script])
}

fn slow(pause: Duration) -> OnOutput {
    Box::new(move |_| {
        thread::sleep(pause);
        Vec::new()
    })
}

/// Reads "pid=123." from the output.
fn pid(session: &mut TestSession) -> u32 {
    session.wait_for(".");
    let start = session.output.split("pid=").nth(1).expect("a pid");
    start.split('.').next().unwrap().parse().unwrap()
}

fn runs(pid: u32) -> bool {
    // A process that nobody has collected yet has ended too.
    fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| !stat.contains(") Z "))
}

fn wait_until_gone(pid: u32) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while runs(pid) {
        assert!(Instant::now() < deadline, "process {pid} still runs");
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn echo_and_exit_code() {
    // The shell ends while the sink still has the first line.
    let script = "echo first; sleep 0.1; echo second; echo last; exit 3";
    let sink = slow(Duration::from_millis(500));
    let mut session = TestSession::with_sink(SH, &["-c", script], sink);
    assert_eq!(session.end(), LocalEnd::Exited(Some(3)));
    assert_eq!(session.output, "first\r\nsecond\r\nlast\r\n");
}

/// This checks the test session itself: the other tests rely on it.
#[test]
fn a_letter_in_two_pieces_is_one_letter() {
    let mut session = sh(r"printf '\320'; sleep 0.3; printf '\237\321'; sleep 0.3; printf '\200'");
    session.end();
    assert_eq!(session.output, "Пр");
}

#[test]
fn a_killed_shell_has_no_code() {
    assert_eq!(sh("kill -9 $$").end(), LocalEnd::Exited(None));
}

#[test]
fn input_and_replies_reach_the_program() {
    let reply = |bytes: &[u8]| match bytes.contains(&b'?') {
        true => b"reply\n".to_vec(),
        false => Vec::new(),
    };
    let mut session = TestSession::with_sink(SH, &[], Box::new(reply));
    session.send("stty -echo; printf '%s' '?'; read -r a; echo \"got-$a\"\n");
    session.wait_for("got-reply");
    session.send("exit 0\n");
    assert_eq!(session.end(), LocalEnd::Exited(Some(0)));
}

#[test]
fn a_large_paste_arrives_whole() {
    const SIZE: usize = 3_000_000;
    let mut session = sh(&format!(
        "stty raw -echo; echo ready; head -c {SIZE} | wc -c"
    ));
    session.wait_for("ready");
    session.handle.send(vec![b'x'; SIZE - 1]);
    session.handle.send(vec![b'x']);
    session.wait_for(&SIZE.to_string());
}

#[test]
fn resize_reaches_the_program() {
    let mut session = TestSession::start(SH, &[]);
    session.send("stty size\n");
    session.wait_for("30 100");
    session.handle.resize(123, 45);
    session.send("stty size\n");
    session.wait_for("45 123");
    // The library would stop the whole program on a size that the system refuses.
    session.handle.resize(0, 0);
    session.send("stty size\n");
    session.wait_for("1 1");
    session.close();
}

#[test]
fn the_shell_starts_at_home_with_a_known_terminal() {
    let mut session = sh("echo \"$TERM|$(pwd -P)|\"");
    session.end();
    let home = fs::canonicalize(std::env::home_dir().unwrap()).unwrap();
    assert_ne!(home, std::env::current_dir().unwrap());
    let expected = format!("xterm-256color|{}|", home.display());
    assert_eq!(session.output.trim_end(), expected);
}

#[test]
fn close_ends_the_shell() {
    for script in [
        "echo pid=$$.; sleep 60",
        "echo pid=$$.; yes",
        // Only a kill ends this one.
        "trap '' HUP; echo pid=$$.; while :; do sleep 1; done",
    ] {
        let mut session = sh(script);
        let pid = pid(&mut session);
        assert!(runs(pid));
        let (end, took) = session.close();
        assert_eq!(end, LocalEnd::Exited(None));
        assert!(took < Duration::from_secs(2), "{script}: {took:?}");
        wait_until_gone(pid);
    }
}

#[test]
fn close_ends_what_runs_in_the_shell() {
    let mut session = sh("sh -c 'echo pid=$$.; exec yes'; echo after");
    let pid = pid(&mut session);
    session.close();
    wait_until_gone(pid);
}

#[test]
fn close_works_at_any_time() {
    let mut session = sh("sleep 60");
    let (end, took) = session.close();
    assert_eq!(end, LocalEnd::Exited(None));
    assert!(took < Duration::from_secs(2), "{took:?}");
    // The end was the last call. These do nothing.
    session.handle.close();
    session.handle.resize(1, 1);
    session.send("late");
}

#[test]
fn a_program_left_behind_does_not_hold_the_end() {
    let start = Instant::now();
    // A busy window: there is always more output.
    let script = "trap '' HUP; yes & echo pid=$!.; exit 4";
    let sink = slow(Duration::from_millis(2));
    let mut session = TestSession::with_sink(SH, &["-c", script], sink);
    assert_eq!(session.end(), LocalEnd::Exited(Some(4)));
    assert!(start.elapsed() < Duration::from_secs(10));
    wait_until_gone(pid(&mut session));
}

#[test]
fn missing_program_is_an_error() {
    let mut session = TestSession::start("/no/such/shell", &[]);
    let LocalEnd::Failed(text) = session.end() else {
        panic!("it started");
    };
    assert_eq!(text, "the program was not found");

    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("no program");
    fs::write(&file, "text").unwrap();
    let mut session = TestSession::start(file, &[]);
    assert!(matches!(session.end(), LocalEnd::Failed(_)));
}
