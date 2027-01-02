//! Other programs for the tests: copies of this test program that run a single test.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::Child;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs};

use tempfile::TempDir;

/// The name of the real program.
pub const NAME: &str = "mRemoteX.exe";
const STARTED: &str = "MRX_STARTED_BY_A_TEST";

/// Tests that are only a part of another one do nothing if somebody runs them alone.
pub fn is_started_by_a_test() -> bool {
    env::var_os(STARTED).is_some()
}

pub struct TestProgram {
    folder: TempDir,
    exe: PathBuf,
}

impl TestProgram {
    pub fn copy_as(name: &str) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let exe = folder.path().join(name);
        fs::copy(env::current_exe().unwrap(), &exe).unwrap();
        Self { folder, exe }
    }

    pub fn folder(&self) -> &Path {
        self.folder.path()
    }

    /// Runs one ignored test, with its own data folder.
    pub fn command(&self, test: &str) -> Command {
        let mut command = Command::new(&self.exe);
        command
            .args(["--exact", test, "--ignored", "--nocapture"])
            .env(STARTED, "1")
            .env("APPDATA", self.folder())
            .stdin(Stdio::null());
        command
    }
}

/// Waits for the end of the program.
pub fn output_of(mut command: Command) -> Output {
    let start = Instant::now();
    loop {
        match command.output() {
            // Linux: a program that another test has just started holds the copy open for a moment.
            Err(error)
                if error.kind() == ErrorKind::ExecutableFileBusy
                    && start.elapsed() < Duration::from_secs(10) =>
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            result => return result.unwrap(),
        }
    }
}

/// Waits for the end of the program. Its test must have run and passed.
pub fn run(command: Command) {
    let output = output_of(command);
    let text = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    let passed = output.status.success() && text.contains("1 passed");
    assert!(passed, "{}\n{text}\n{errors}", output.status);
}

#[cfg(windows)]
/// A program that goes on beside the test.
pub struct Running(pub Child);

#[cfg(windows)]
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
