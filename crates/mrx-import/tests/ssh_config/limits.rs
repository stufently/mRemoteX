//! Files that are too big, or made to keep the program busy.

use std::time::{Duration, Instant};

use mrx_import::SshConfigError;

use crate::sample::{Home, error, read};

const MIB: usize = 1024 * 1024;

fn is_too_big(text: &str) {
    let begin = Instant::now();
    assert_eq!(error(text), Some(SshConfigError::TooBig));
    assert!(begin.elapsed() < Duration::from_secs(10));
}

fn hosts(count: usize) -> String {
    let names = (0..count).map(|number| format!(" {number}"));
    format!("Host{}\n", names.collect::<String>())
}

#[test]
fn all_files_together_have_a_size() {
    let home = Home::new();
    let begin = "Include more\n#";
    home.write("more", "#".repeat(MIB / 2));
    let rest = "#".repeat(MIB / 2 - begin.len());
    assert!(home.try_read(format!("{begin}{rest}")).is_ok());
    let error = home.try_read(format!("{begin}{rest}#")).err();
    assert_eq!(error, Some(SshConfigError::TooBig));
}

#[test]
fn there_are_only_so_many_files() {
    let home = Home::new();
    home.write("empty", "");
    // The first one counts, too.
    assert!(home.try_read("Include empty\n".repeat(999)).is_ok());
    let error = home.try_read("Include empty\n".repeat(1000)).err();
    assert_eq!(error, Some(SshConfigError::TooBig));
}

#[test]
fn there_are_only_so_many_servers() {
    // The folder is one of the 15,000.
    assert_eq!(read(&hosts(14_999)).import.nodes.len(), 15_000);
    is_too_big(&hosts(15_000));
}

#[test]
fn long_text_for_all_is_too_much() {
    is_too_big(&format!("User {}\n{}", "x".repeat(4096), hosts(3000)));
}

#[test]
fn hard_work_is_refused() {
    let many = hosts(14_000);
    is_too_big(&(many.clone() + &"Host *\nUser x\n".repeat(50_000)));
    is_too_big(&(many.clone() + "Host" + &" *a".repeat(300_000)));
    is_too_big(&(many + &"IdentityFile none\n".repeat(50_000)));
}
