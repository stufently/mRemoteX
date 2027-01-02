//! The text of the commands and the reading of answers, without a server.

mod ask;
mod attach;
mod create;
mod end;
mod pane;
mod poll;
mod poll_agents;
mod poll_hooks;
mod poll_names;
mod poll_problems;

use mrx_tmux::{Mark, SessionKey};

/// The marks of `mark()` and of another call.
const N: &str = "MRX0102030405060708";
const OTHER: &str = "MRX1112131415161718";

fn mark() -> Mark {
    Mark::new([1, 2, 3, 4, 5, 6, 7, 8])
}

const KEY: SessionKey = SessionKey {
    server_pid: 812,
    server_start: 1_798_300_000,
    id: 3,
    created: 1_798_300_100,
};

/// An answer with "~" for the mark.
fn marked(text: &str) -> Vec<u8> {
    text.replace('~', N).into_bytes()
}

fn text(script: &mrx_tmux::Script) -> String {
    assert_eq!(script.command, "/bin/sh");
    String::from_utf8(script.stdin.clone()).unwrap()
}
