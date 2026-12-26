//! Sessions with the shells of Windows.
#![cfg(windows)]

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Once;
use std::thread;
use std::time::Duration;

use common::{OnOutput, TestSession};
use mrx_local::{LocalEnd, ThisComputer, installed_shells};
use windows_sys::Win32::System::LibraryLoader::{
    LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories,
};

/// As in the first line of the program: the terminal library asks for a "conpty.dll",
/// does not find it and has to take the functions of Windows.
fn only_system_dlls() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // SAFETY: the function only takes a number.
        let done = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
        assert_ne!(done, 0);
    });
}

fn system32(program: &str) -> PathBuf {
    let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
    windows.join("System32").join(program)
}

/// A terminal that answers the question of a new console, which waits for the answer.
fn answering(pause: Duration) -> OnOutput {
    Box::new(move |bytes| {
        thread::sleep(pause);
        match bytes.windows(3).any(|part| part == b"\x1b[c") {
            true => b"\x1b[?6c".to_vec(),
            false => Vec::new(),
        }
    })
}

fn start(program: PathBuf, args: &[&str], pause: Duration) -> TestSession {
    only_system_dlls();
    TestSession::with_sink(program, args, answering(pause))
}

fn cmd(args: &[&str]) -> TestSession {
    start(system32("cmd.exe"), args, Duration::ZERO)
}

fn powershell(args: &[&str], pause: Duration) -> TestSession {
    let args = [&["-NoLogo", "-NoProfile"], args].concat();
    start(
        system32(r"WindowsPowerShell\v1.0\powershell.exe"),
        &args,
        pause,
    )
}

fn runs(pid: &str) -> bool {
    let list = Command::new(system32("tasklist.exe"))
        .args(["/NH", "/FI", &format!("PID eq {pid}")])
        .output()
        .unwrap();
    assert!(list.status.success());
    let list = String::from_utf8_lossy(&list.stdout).into_owned();
    list.split_whitespace().any(|word| word == pid)
}

#[test]
fn cmd_runs_from_a_path_with_spaces() {
    let folder = tempfile::tempdir().unwrap();
    let inner = folder.path().join("two words");
    fs::create_dir(&inner).unwrap();
    // Without quotes Windows tries this program first.
    fs::copy(system32("hostname.exe"), folder.path().join("two.exe")).unwrap();
    let program = inner.join("cmd.exe");
    fs::copy(system32("cmd.exe"), &program).unwrap();

    let mut session = start(
        program,
        &["/d", "/c", "echo it runs& exit 3"],
        Duration::ZERO,
    );
    assert_eq!(session.end(), LocalEnd::Exited(Some(3)));
    assert!(session.output.contains("it runs"), "{:?}", session.output);
}

#[test]
fn the_end_comes_after_the_whole_output() {
    let script = "(for /L %i in (1,1,3000) do @echo line-%i-)& echo the-last& exit 3";
    let mut session = cmd(&["/d", "/c", script]);
    assert_eq!(session.end(), LocalEnd::Exited(Some(3)));
    for text in ["line-1-", "line-1500-", "line-3000-", "the-last"] {
        assert!(session.output.contains(text), "no {text}");
    }
}

#[test]
fn powershell_echoes_cyrillic() {
    let mut session = powershell(&[], Duration::ZERO);
    session.wait_for(">");
    session.send("'При' + 'вет, мир'\r");
    session.wait_for("Привет, мир");
    session.send("exit 5\r");
    assert_eq!(session.end(), LocalEnd::Exited(Some(5)));
}

#[test]
fn resize_reaches_the_program() {
    let mut session = powershell(&[], Duration::ZERO);
    session.wait_for(">");
    session.handle.resize(77, 33);
    session.send("'size-' + [Console]::WindowWidth + '-' + [Console]::WindowHeight\r");
    session.wait_for("size-77-33");
    session.close();
}

#[test]
fn the_shell_starts_at_home_with_a_known_terminal() {
    let mut session = cmd(&["/d", "/c", "echo [%TERM%] [%CD%]"]);
    session.end();
    let home = std::env::home_dir().unwrap();
    let expected = format!("[xterm-256color] [{}]", home.display());
    assert!(session.output.contains(&expected), "{:?}", session.output);
}

/// The slow sink leaves more output waiting than the pipes can hold. Before Windows 11
/// 24H2 a console that nobody reads could not even be closed then.
#[test]
fn close_ends_the_shell_during_a_flood() {
    let flood = "'pid=' + $PID + '.'; while (1) { 'y' * 90 }";
    let mut session = powershell(&["-Command", flood], Duration::from_millis(50));
    session.wait_for("yyy");
    let pid = session.output.split("pid=").nth(1).unwrap();
    let pid = pid.split('.').next().unwrap().to_owned();
    assert!(runs(&pid));
    thread::sleep(Duration::from_secs(3));

    let (end, took) = session.close();
    assert_eq!(end, LocalEnd::Exited(None));
    assert!(took < Duration::from_secs(3), "{took:?}");
    assert!(!runs(&pid), "the shell still runs");
}

#[test]
fn close_ends_an_idle_shell() {
    let mut session = cmd(&["/d"]);
    session.wait_for(">");
    let (end, took) = session.close();
    assert_eq!(end, LocalEnd::Exited(None));
    assert!(took < Duration::from_secs(3), "{took:?}");
}

#[test]
fn missing_program_is_an_error() {
    let mut session = start(r"C:\no such folder\cmd.exe".into(), &[], Duration::ZERO);
    assert!(matches!(session.end(), LocalEnd::Failed(_)));
}

#[test]
fn the_shells_of_this_computer_are_found() {
    let ids: Vec<_> = installed_shells(&ThisComputer)
        .into_iter()
        .map(|shell| shell.id)
        .collect();
    for id in ["powershell", "cmd"] {
        assert!(ids.iter().any(|found| found == id), "no {id} in {ids:?}");
    }
}
