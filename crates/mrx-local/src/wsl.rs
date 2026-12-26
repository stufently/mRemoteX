//! The distributions of the Windows Subsystem for Linux.

use std::io::Read as _;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// `wsl.exe` waits for its service, which may not answer.
const LIMIT: Duration = Duration::from_secs(5);
/// How long the end of a process that was told to end may take.
const KILL_LIMIT: Duration = Duration::from_secs(1);
/// Far more than the names of all distributions.
const MAX_LIST: u64 = 64 * 1024;
/// How often to look whether a process has ended.
const PAUSE: Duration = Duration::from_millis(10);
/// They belong to Docker Desktop and have no shell for people.
const HIDDEN: [&str; 2] = ["docker-desktop", "docker-desktop-data"];

/// Reads what `wsl.exe --list --quiet` prints: UTF-16LE, one name in a line.
pub fn parse_wsl_list(output: &[u8]) -> Vec<String> {
    let (units, _) = output.as_chunks::<2>();
    let text: Vec<u16> = units.iter().map(|unit| u16::from_le_bytes(*unit)).collect();
    String::from_utf16_lossy(&text)
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty() && !HIDDEN.contains(name))
        // A name goes to a menu and to a command line.
        .filter(|name| !name.contains(|c: char| c.is_control() || c == '\u{fffd}'))
        .map(str::to_owned)
        .collect()
}

/// Asks `wsl.exe` for the list. Nothing if it fails or does not end in time: then the
/// output is an error text and not a list.
pub(crate) fn list(wsl: &Path) -> Option<Vec<u8>> {
    let mut command = Command::new(wsl);
    // With this variable the list would come in UTF-8.
    command.args(["--list", "--quiet"]).env_remove("WSL_UTF8");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

        // A program with a window has no console, so Windows would show a new one.
        command.creation_flags(CREATE_NO_WINDOW);
    }
    output_of(command, LIMIT)
}

/// The output of a command that succeeds within the limit. Otherwise it is ended.
fn output_of(mut command: Command, limit: Duration) -> Option<Vec<u8>> {
    let deadline = Instant::now() + limit;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let output = read_until(&mut child, deadline);
    // The process may stay after it has closed its output.
    while output.is_some() && Instant::now() < deadline {
        match child.try_wait() {
            Ok(Some(status)) => return output.filter(|_| status.success()),
            Ok(None) => thread::sleep(PAUSE),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let end = Instant::now() + KILL_LIMIT;
    while Instant::now() < end && matches!(child.try_wait(), Ok(None)) {
        thread::sleep(PAUSE);
    }
    None
}

/// Everything until the end of the output. The thread is not waited for: a process that
/// the command has started may keep the pipe open after its end.
fn read_until(child: &mut Child, deadline: Instant) -> Option<Vec<u8>> {
    let stdout = child.stdout.take()?;
    let (sender, receiver) = mpsc::channel();
    let reader = thread::Builder::new().spawn(move || {
        let mut output = Vec::new();
        let read = stdout.take(MAX_LIST).read_to_end(&mut output);
        let _ = sender.send(read.map(|_| output));
    });
    reader.ok()?;
    let left = deadline.saturating_duration_since(Instant::now());
    receiver.recv_timeout(left).ok()?.ok()
}

#[cfg(test)]
mod tests;
