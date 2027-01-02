//! A password must not leave the program: not with its output, not in a text or the `Debug` of
//! an event, and not in a file that can be read. A copy of the test program lives through
//! everything that can go wrong and prints what it shows and hears; this test reads all of it.

mod agent_setup;
mod connection;
mod damage;
mod dropped;
mod finding;
mod import;
mod import_files;
mod imported;
mod key_files;
mod links;
mod master;
mod program;
mod search;
pub mod server;
mod server_copies;
mod sessions;
mod tmux;
pub mod window;

use std::fs;
use std::path::Path;

use crate::test_program::{self, TestProgram};
use search::search;
pub use window::open_folder;

/// Not only ASCII, and long enough for a master password.
const SECRET: &str = "hunter2-Щука";

/// The names of the data folders begin so. The program leaves them for this test.
const OPEN: &str = "data-open";
const VAULT: &str = "data-vault";
const IMPORTED: &str = "data-imported";

/// What the program must have gone through: its lines of the output begin so.
const STEPS: [&str; 28] = [
    "login",
    "finding",
    "tree",
    "ending",
    "refused",
    "creating",
    "tmux",
    "agents",
    "agent setup",
    "agent folder",
    "alerts",
    "copy",
    "server copies",
    "link",
    "dropped",
    "import",
    "import file",
    "import password",
    "import not saved",
    "imported",
    "not saved",
    "settings",
    "master",
    "damaged",
    "event",
    "key file",
    "question",
    "panic",
];

fn tell(step: &str, text: impl std::fmt::Display) {
    for line in text.to_string().lines() {
        println!("{step}: {line}");
    }
}

#[test]
fn no_secret_leaves_the_program() {
    let program = TestProgram::copy_as(test_program::NAME);
    let name = "main_window::tests::leaks::program::a_program_with_a_password";
    let output = test_program::output_of(program.command(name));
    let mut leaks = Vec::new();
    for (name, bytes) in [("stdout", &output.stdout), ("stderr", &output.stderr)] {
        for line in bytes.split(|byte| *byte == b'\n') {
            leaks.extend(search(name, line));
        }
    }
    let files = [OPEN, VAULT, IMPORTED].map(|start| read_folder(program.folder(), start));
    for (name, content) in files.iter().flatten() {
        leaks.extend(search("the name of a file", name.as_bytes()));
        leaks.extend(search(name, content));
    }
    assert!(leaks.is_empty(), "{}", leaks.join("\n"));

    // The password was there, and the program has come to its end.
    let text = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    let passed = output.status.success() && text.contains("1 passed");
    assert!(passed, "{}\n{text}\n{errors}", output.status);
    for step in STEPS {
        let start = format!("{step}: ");
        assert!(text.lines().any(|line| line.starts_with(&start)), "{step}");
    }
    assert!(errors.contains("sessions.rs:"), "no panic: {errors}");
    let [open, vault, imported] = files;
    let has = |files: &[(String, Vec<u8>)], name: &str| {
        let name = format!("/{name}");
        files.iter().any(|(file, _)| file.ends_with(&name))
    };
    for name in [
        "connections.json",
        "connections.json.bak",
        "secrets.mrx",
        "secrets.mrx.bak",
        "known_hosts.json",
        "session.json",
        "settings.json",
    ] {
        assert!(has(&open, name), "{name}");
    }
    assert!(has(&vault, "vault.mrx") && !has(&vault, "secrets.mrx"));
    // Names of sessions, folders and commands were in it before the master password.
    assert!(!has(&vault, "session.json"));
    assert!(has(&imported, "connections.json") && has(&imported, "secrets.mrx"));
}

/// Every file of the folder whose name begins so.
fn read_folder(parent: &Path, start: &str) -> Vec<(String, Vec<u8>)> {
    let entries = |folder: &Path| fs::read_dir(folder).unwrap().map(|entry| entry.unwrap());
    let is_ours = |name: &std::ffi::OsStr| name.to_str().unwrap().starts_with(start);
    let folders = entries(parent).filter(|entry| is_ours(&entry.file_name()));
    let files = folders.flat_map(|folder| entries(&folder.path()));
    files
        .map(|entry| {
            let name = entry.file_name().into_string().unwrap();
            (format!("{start}/{name}"), fs::read(entry.path()).unwrap())
        })
        .collect()
}
