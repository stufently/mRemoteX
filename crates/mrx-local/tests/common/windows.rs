//! The shells of Windows for tests.

use std::path::PathBuf;
use std::process::Command;
use std::sync::Once;
use std::thread;
use std::time::Duration;

use windows_sys::Win32::System::LibraryLoader::{
    LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories,
};

use super::{OnOutput, TestSession};

/// As in the first line of the program: only DLLs from System32.
fn only_system_dlls() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // SAFETY: the function only takes a number.
        let done = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
        assert_ne!(done, 0);
    });
}

pub fn system32(program: &str) -> PathBuf {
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

pub fn start(program: PathBuf, args: &[&str], pause: Duration) -> TestSession {
    only_system_dlls();
    TestSession::with_sink(program, args, answering(pause))
}

pub fn cmd(args: &[&str]) -> TestSession {
    start(system32("cmd.exe"), args, Duration::ZERO)
}

pub fn powershell(args: &[&str], pause: Duration) -> TestSession {
    let args = [&["-NoLogo", "-NoProfile"], args].concat();
    start(
        system32(r"WindowsPowerShell\v1.0\powershell.exe"),
        &args,
        pause,
    )
}

/// Reads "pid=123." from the output.
pub fn pid(session: &mut TestSession) -> String {
    // The console writes a line at once, so the dot comes with the number.
    session.wait_for("pid=");
    let start = session.output.split("pid=").nth(1).unwrap();
    start.split('.').next().unwrap().to_owned()
}

pub fn runs(pid: &str) -> bool {
    let list = Command::new(system32("tasklist.exe"))
        .args(["/NH", "/FI", &format!("PID eq {pid}")])
        .output()
        .unwrap();
    assert!(list.status.success());
    let list = String::from_utf8_lossy(&list.stdout).into_owned();
    list.split_whitespace().any(|word| word == pid)
}
