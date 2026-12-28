//! Commands next to the terminal, and programs one after another on one connection.

mod commands;
#[path = "../common/mod.rs"]
mod common;
mod cut;
mod max_sessions;
mod server;
mod silent;
mod waiting;

use std::sync::Arc;
use std::time::Duration;

use common::{PATIENCE, TestSession, TrustAll, new_store};
use mrx_ssh::{ConnectRequest, ExecError, ExecLimits, ExecOutput, SessionHandle};
use tokio::time::timeout;

const MB: usize = 1024 * 1024;

fn start(request: ConnectRequest) -> TestSession {
    let (_file, keys) = new_store();
    TestSession::start(request, keys, Arc::new(TrustAll))
}

/// Limits that no working command reaches.
const PLENTY: ExecLimits = ExecLimits {
    time: PATIENCE,
    bytes: MB,
};

fn no_longer_than(time: Duration) -> ExecLimits {
    ExecLimits { time, ..PLENTY }
}

async fn exec(
    handle: &SessionHandle,
    command: &'static str,
    limits: ExecLimits,
) -> Result<ExecOutput, ExecError> {
    let answer = handle.exec(command, Vec::new(), limits);
    let answer = timeout(PATIENCE * 2, answer).await.expect("no answer");
    answer.expect("an answer, whatever happens")
}

/// Runs `echo` to see that commands work.
async fn assert_exec_works(handle: &SessionHandle) {
    let output = exec(handle, "echo fine", PLENTY).await.unwrap();
    assert_eq!(output.stdout, b"fine\n");
    assert_eq!(output.status, Some(0));
}
