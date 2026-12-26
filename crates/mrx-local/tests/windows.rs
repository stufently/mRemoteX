//! Sessions with the shells of Windows.
#![cfg(windows)]

mod common;

use std::fs;
use std::time::Duration;

use common::windows::{cmd, powershell, start, system32};
use mrx_local::{LocalEnd, ThisComputer, installed_shells};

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

/// All in one line: on Windows Server 2022 PowerShell sometimes does not see a second line
/// that comes near its next prompt. The line stays in the console until a resize wakes it.
#[test]
fn powershell_echoes_cyrillic() {
    let mut session = powershell(&[], Duration::ZERO);
    session.wait_for(">");
    session.send("'При' + 'вет, мир'; exit 5\r");
    session.wait_for("Привет, мир");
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
