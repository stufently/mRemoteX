//! Alone in its file: the test counts the threads and handles of its own process.
#![cfg(windows)]

mod common;

use std::fs;
use std::io::{self, Read as _};
use std::os::windows::io::AsRawHandle as _;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use common::windows::{cmd, system32};
use mrx_local::LocalEnd;
use windows_sys::Win32::System::Console::{COORD, ClosePseudoConsole, CreatePseudoConsole};

/// What the runtime and the system may keep once for all shells.
const SLACK: usize = 8;
/// How often each of the three cases runs. More than `SLACK`: one handle or thread that a
/// single case leaves behind has to fail the test.
const ROUNDS: usize = SLACK + 4;
const SHELLS: usize = 3 * ROUNDS;

/// Threads and handles of this process.
fn count() -> (usize, usize) {
    let script = format!(
        "$p = Get-Process -Id {}; \"$($p.Threads.Count) $($p.HandleCount)\"",
        std::process::id()
    );
    let output = Command::new(system32(r"WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-Command", &script])
        .output()
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    let mut numbers = text.split_whitespace().map(|word| word.parse().unwrap());
    (numbers.next().unwrap(), numbers.next().unwrap())
}

/// Opens and closes a console without a shell, with nothing of our own around it.
fn open_and_close_bare() {
    let (mut output, console_output) = io::pipe().unwrap();
    let (console_input, input) = io::pipe().unwrap();
    let mut console = 0;
    // SAFETY: the pipes are open, and the console is closed once.
    let result = unsafe {
        CreatePseudoConsole(
            COORD { X: 80, Y: 25 },
            console_input.as_raw_handle(),
            console_output.as_raw_handle(),
            0,
            &mut console,
        )
    };
    assert_eq!(result, 0);
    drop((console_input, console_output));
    let reader = thread::spawn(move || output.read_to_end(&mut Vec::new()));
    // SAFETY: see above.
    unsafe { ClosePseudoConsole(console) };
    reader.join().unwrap().unwrap();
    drop(input);
}

fn open_and_close(exits: bool) {
    let mut session = cmd(&["/d"]);
    session.wait_for(">");
    if exits {
        session.send("exit 7\r");
        assert_eq!(session.end(), LocalEnd::Exited(Some(7)));
    } else {
        assert_eq!(session.close().0, LocalEnd::Exited(None));
    }
}

/// Windows refuses the program only after the console is there.
fn fail_to_start() {
    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().join("no-program.exe");
    fs::write(&program, "This is only a text.").unwrap();
    let start = Instant::now();
    let mut session = common::windows::start(program, &[], Duration::ZERO);
    let end = session.end();
    assert!(matches!(end, LocalEnd::Failed(_)), "{end:?}");
    assert!(start.elapsed() < Duration::from_secs(5));
}

/// Every thread of a closed shell would keep its buffer of up to 1 MB.
#[test]
fn closed_shells_leave_nothing_behind() {
    // What is created once is not a leak.
    open_and_close(false);
    open_and_close(true);
    fail_to_start();
    let _ = count();
    thread::sleep(Duration::from_secs(1));
    let start = count();
    for _ in 0..SHELLS {
        open_and_close_bare();
    }
    let before = count();
    // Windows before 11 24H2 itself keeps one handle for every console that was closed.
    let kept = before.1.saturating_sub(start.1);
    assert!(kept <= SHELLS + SLACK, "handles of bare consoles: {kept}");
    let allowed = (before.0 + SLACK, before.1 + kept + SLACK);
    for number in 0..SHELLS {
        match number % 3 {
            0 => open_and_close(false),
            1 => open_and_close(true),
            _ => fail_to_start(),
        }
    }
    // The threads may still be on their way out.
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut after = count();
    while (after.0 > allowed.0 || after.1 > allowed.1) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(500));
        after = count();
    }
    println!("bare consoles keep {kept} handles");
    println!("threads and handles: {before:?}, {after:?} after {SHELLS} shells");
    assert!(after.0 <= allowed.0, "threads: {before:?} {after:?}");
    assert!(after.1 <= allowed.1, "handles: {before:?} {after:?}");
}
