//! How sessions with the shells of Windows end.
#![cfg(windows)]

mod common;

use std::thread;
use std::time::{Duration, Instant};

use common::windows::{cmd, pid, powershell, runs, start, system32};
use mrx_local::LocalEnd;

/// The slow sink leaves more output waiting than the pipes can hold. Before Windows 11
/// 24H2 a console that nobody reads could not even be closed then.
#[test]
fn close_ends_the_shell_during_a_flood() {
    let flood = "'pid=' + $PID + '.'; while (1) { 'y' * 90 }";
    let mut session = powershell(&["-Command", flood], Duration::from_millis(50));
    session.wait_for("yyy");
    let pid = pid(&mut session);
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

/// It gets the message that the console closes and stays. Only a kill ends it before
/// Windows itself loses patience.
#[test]
fn close_ends_a_shell_that_does_not_want_to() {
    let script = "Add-Type 'using System.Runtime.InteropServices; public class Stay { \
        delegate bool Handler(int reason); \
        [DllImport(\"kernel32\")] static extern bool SetConsoleCtrlHandler(Handler h, bool add); \
        static Handler handler = reason => { System.Threading.Thread.Sleep(60000); return true; }; \
        public static void Do() { SetConsoleCtrlHandler(handler, true); } }'; \
        [Stay]::Do(); 'pid=' + $PID + '.'; Start-Sleep 60";
    let mut session = powershell(&["-Command", script], Duration::ZERO);
    let pid = pid(&mut session);
    let (end, took) = session.close();
    assert_eq!(end, LocalEnd::Exited(None));
    assert!(took < Duration::from_secs(4), "{took:?}");
    assert!(!runs(&pid), "the shell still runs");
}

/// A shell must not get the pipes of another one: its output would not end before both.
#[test]
fn a_shell_ends_while_a_later_one_goes_on() {
    let mut first = cmd(&["/d"]);
    first.wait_for(">");
    let mut second = cmd(&["/d"]);
    second.wait_for(">");
    first.send("exit 6\r");
    let start = Instant::now();
    assert_eq!(first.end(), LocalEnd::Exited(Some(6)));
    assert!(start.elapsed() < Duration::from_secs(3));
    second.send("echo still-%OS%\r");
    second.wait_for("still-Windows_NT");
    second.close();
}

#[test]
fn a_program_left_behind_does_not_hold_the_end() {
    let script = "start /b ping -n 60 127.0.0.1& echo the-last& exit 4";
    let mut session = cmd(&["/d", "/c", script]);
    let start = Instant::now();
    assert_eq!(session.end(), LocalEnd::Exited(Some(4)));
    assert!(start.elapsed() < Duration::from_secs(15));
    assert!(session.output.contains("the-last"), "{:?}", session.output);
}

/// When the shell ends, the pipe and the console still hold output.
#[test]
fn a_slow_window_gets_the_whole_output() {
    let script = "(for /L %i in (1,1,3000) do @echo line-%i-)& echo the-last& exit 3";
    let pause = Duration::from_millis(100);
    let mut session = start(system32("cmd.exe"), &["/d", "/c", script], pause);
    assert_eq!(session.end(), LocalEnd::Exited(Some(3)));
    for text in ["line-1-", "line-1500-", "line-2990-", "the-last"] {
        assert!(session.output.contains(text), "no {text}");
    }
}
