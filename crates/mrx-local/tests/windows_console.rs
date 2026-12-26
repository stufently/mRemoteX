//! Alone in its file: the test kills every console that its own process has started.
#![cfg(windows)]

mod common;

use std::process::Command;

use common::windows::{cmd, system32};

/// The console has gone without a word: the sink still gets its end.
#[test]
fn the_session_ends_with_its_console() {
    let mut session = cmd(&["/d"]);
    session.wait_for(">");
    let script = format!(
        "$all = @(Get-CimInstance Win32_Process -Filter \"ParentProcessId = {} AND \
         (Name = 'conhost.exe' OR Name = 'OpenConsole.exe')\"); \
         foreach ($one in $all) {{ Stop-Process -Force -Id $one.ProcessId }}; $all.Count",
        std::process::id()
    );
    let output = Command::new(system32(r"WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-Command", &script])
        .output()
        .unwrap();
    let count = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    // One is the console of the shell, the other may belong to this command.
    assert!(
        count == "1" || count == "2",
        "{count:?} consoles: {output:?}"
    );
    session.handle.resize(50, 20);
    session.handle.resize(60, 30);
    // Which code the shell has now is up to Windows.
    println!("{:?}", session.end());
}
