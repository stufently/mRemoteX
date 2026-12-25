//! Every user-visible string of the application lives here.

use std::error::Error;
use std::fmt::Display;
use std::path::Path;
use std::time::Duration;

use mrx_ssh::{HostId, SshError};
use mrx_term::GridSize;

use crate::connect_form::FormError;
use crate::load_test::Validity;

pub const APP_TITLE: &str = "mRemoteX";
pub const CANCEL: &str = "Cancel";
pub const PASTE: &str = "Paste";
pub const PASTE_WARNING: &str = "The program in the terminal may run these lines at once.";
pub const LARGE_PASTE_WARNING: &str = "Sending this much text can take a while.";
pub const PASTE_TOO_LARGE: &str = "Too much text to paste";
pub const PASTE_TOO_LARGE_ADVICE: &str =
    "The clipboard has more than 16 MB of text. Copy it to the server as a file.";

/// The commit that this program was built from. Only GitHub Actions names it.
pub fn build() -> String {
    build_name(option_env!("GITHUB_SHA"))
}

fn build_name(commit: Option<&str>) -> String {
    let short = commit.and_then(|commit| commit.get(..7));
    short.unwrap_or("local build").to_owned()
}

/// The tester has to say which build it was.
pub fn window_title() -> String {
    format!("{APP_TITLE} ({})", build())
}

pub fn paste_title(lines: usize) -> String {
    match lines {
        1 => "Paste a line that ends with Enter?".into(),
        _ => format!("Paste {lines} lines?"),
    }
}

pub fn large_paste_title(bytes: u64) -> String {
    format!("Paste {}?", mb(bytes))
}

pub fn window_open_failed(error: impl Display) -> String {
    format!("mRemoteX could not open its window and will close.\n\n{error:#}")
}

pub fn no_runtime(error: impl Display) -> String {
    format!("mRemoteX could not start its network threads and will close.\n\n{error}")
}

pub fn no_dll_rule(error: impl Display) -> String {
    format!("mRemoteX could not keep foreign DLLs out and will close.\n\n{error}")
}

pub fn internal_error(location: impl Display) -> String {
    format!("mRemoteX ran into an internal error.\n\nLocation: {location}")
}

pub const HOST: &str = "Host";
pub const HOST_EXAMPLE: &str = "server.example.com";
pub const PORT: &str = "Port";
pub const PORT_EXAMPLE: &str = "22";
pub const USER: &str = "User";
pub const USER_EXAMPLE: &str = "root";
pub const KEY_FILE: &str = "Key file (empty: use password)";
pub const KEY_FILE_EXAMPLE: &str = r"C:\Users\me\.ssh\id_ed25519";
pub const SECRET: &str = "Password / passphrase";
pub const CONNECT: &str = "Connect";
pub const CONNECT_MANY: &str = "Connect ×10";
pub const START_HINT: &str = "Fill in the fields above and press Connect.";

pub const CLOSE: &str = "Close";
pub const CLOSE_TAB: &str = "Close tab";
pub const CONNECTING: &str = "Connecting…";
pub const CONNECTED: &str = "Connected";
pub const CONNECTION_CLOSED: &str = "Connection closed";
pub const SESSION_BROKE: &str =
    "Connection closed: the session stopped because of an internal error.";

pub const LOAD_TEST: &str = "Load test";
pub const LOAD_TEST_WARNING: &str = "Load test types commands into the shells of your servers: \
    Fill scrollback in every connected tab, Flood in the active one. Both end by themselves.";
pub const FILL_SCROLLBACK: &str = "Fill scrollback (all connected tabs)";
pub const FLOOD: &str = "Flood active tab 60 s";
pub const COPY_REPORT: &str = "Copy report";
pub const COPY_FAILED: &str = "Could not copy: another program is using the clipboard";
pub const REPORT_COPIED: &str =
    "The report is on the clipboard. It has no addresses or user names.";

pub const KEY_ORDER_OFF: &str = "Keyboard order protection is off";

pub const NO_DATA_DIR: &str = "mRemoteX cannot keep the keys of servers, so it does not connect: \
    the variable APPDATA does not name a folder.";

pub const DATA_FOLDER_IN_USE: &str = "This data folder is in use by another copy of mRemoteX";
#[expect(dead_code, reason = "the start of task 12 shows it")]
pub const SECRETS_UNREADABLE: &str = "Windows cannot open the saved passwords. \
    This happens after a move to another computer or account.";

pub const UNKNOWN_KEY: &str = "Do you trust this server?";
pub const UNKNOWN_KEY_TEXT: &str = "mRemoteX has not seen this server before. \
    Compare the fingerprint with the one that the owner of the server gives you.";
pub const TRUST: &str = "Trust and connect";
pub const CHANGED_KEY: &str = "The key of the server has changed";
pub const CHANGED_KEY_TEXT: &str = "Somebody may be intercepting the connection, or the server \
    was reinstalled. mRemoteX did not connect.";
pub const SERVER: &str = "Server";
pub const ALGORITHM: &str = "Algorithm";
pub const FINGERPRINT: &str = "Fingerprint";
pub const OLD_FINGERPRINT: &str = "Trusted fingerprint";
pub const NEW_FINGERPRINT: &str = "Fingerprint now";

/// The labels of the load test report.
pub mod report {
    pub const VERSION: &str = "mRemoteX version";
    pub const BUILD: &str = "Build";
    pub const SYSTEM: &str = "System";
    pub const SCALE: &str = "Display scale";
    pub const GRID: &str = "Grid";
    pub const CONNECTED: &str = "Connected tabs";
    pub const SCROLLBACK: &str = "Shortest scrollback (lines)";
    pub const NARROWEST: &str = "Narrowest terminal (columns)";
    pub const WIDEST: &str = "Widest terminal (columns)";
    pub const PRIVATE: &str = "Private Bytes now";
    pub const FLOOD: &str = "Last flood";
    pub const FLOOD_VALID: &str = "Flood valid";
    pub const FLOOD_BEFORE: &str = "Private Bytes before the flood";
    pub const FLOOD_MAX: &str = "Highest Private Bytes during the flood";
    pub const FLOOD_AFTER: &str = "Private Bytes after the flood";
    pub const FLOOD_OUTPUT: &str = "Output processed";
    pub const FLOOD_PAUSE: &str = "Longest pause in the output";
    pub const FLOOD_CONTROL: &str = "Control line arrived";
    pub const YES: &str = "yes";
    pub const NO: &str = "no";
    pub const NOT_YET: &str = "not yet";
    pub const NONE: &str = "none";
}

pub fn form_error(error: FormError) -> &'static str {
    match error {
        FormError::HostEmpty => "Enter the host.",
        FormError::UserEmpty => "Enter the user.",
        FormError::BadPort => "The port must be a number from 1 to 65535.",
        FormError::SecretOrKeyRequired => "Enter a password or the path of a key file.",
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub const UNKNOWN_PROCESSOR: &str = "unknown processor";

/// The system for the report, with the processors of the computer and of this program.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn windows(version: &str, computer: &str, program: &str) -> String {
    let emulated = computer != program && computer != UNKNOWN_PROCESSOR;
    let emulation = if emulated {
        format!(" (emulates {program} for this program)")
    } else {
        String::new()
    };
    format!("Windows {version}, {computer}{emulation}")
}

/// As Windows counts: 1 MB is 1024 × 1024 bytes.
pub fn mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / (1024. * 1024.))
}

pub fn percent(share: f32) -> String {
    format!("{:.0}%", share * 100.)
}

pub fn seconds(time: Duration) -> String {
    format!("{:.2} s", time.as_secs_f64())
}

pub fn grid(size: GridSize) -> String {
    format!("{} x {}", size.cols, size.rows)
}

pub fn flood_state(running: bool, seconds: u64) -> String {
    match running {
        true => format!("running for {seconds} s"),
        false => format!("ended after {seconds} s"),
    }
}

pub fn flood_validity(validity: Validity) -> &'static str {
    match validity {
        Validity::NotYet => report::NOT_YET,
        Validity::Valid => report::YES,
        Validity::NoControlLine => {
            "no, repeat it: the control line did not arrive. The server needs timeout and yes."
        }
        Validity::TooShort => "no, repeat it: the control line came too early",
        Validity::NotTheFlood => {
            "no, repeat it: most of the output did not come from yes, or there was too little of it"
        }
    }
}

pub fn flood_status(running: bool, seconds: u64, bytes: u64, measured: bool) -> String {
    let next = match (running, measured) {
        (true, _) => "",
        (false, false) => ", measuring memory…",
        (false, true) => ", the report is ready",
    };
    format!(
        "Flood {}, {}{next}",
        flood_state(running, seconds),
        mb(bytes)
    )
}

pub fn memory(private_bytes: u64, working_set: u64) -> String {
    let (private, working) = (mb(private_bytes), mb(working_set));
    format!("Private Bytes: {private}    Working Set: {working}")
}

pub fn memory_unknown(error: impl Display) -> String {
    format!("Memory: unknown ({error})")
}

pub fn tabs_and_grid(tabs: usize, size: GridSize) -> String {
    format!("Tabs: {tabs}    Grid: {}", grid(size))
}

pub fn address(host: &HostId) -> String {
    match host.host() {
        ipv6 if ipv6.contains(':') => format!("[{ipv6}]:{}", host.port()),
        name => format!("{name}:{}", host.port()),
    }
}

pub fn shell_exited(status: u32) -> String {
    format!("{CONNECTION_CLOSED} (exit status {status})")
}

pub fn session_failed(error: &SshError, known_hosts: &Path) -> String {
    match error {
        SshError::HostKeyNotSaved(reason) => format!(
            "Not connected: you accepted the host key, but it could not be saved in {}: {reason}",
            known_hosts.display()
        ),
        SshError::ConnectionLost => format!("Disconnected: {error}"),
        SshError::Network(detail) => format!("Not connected: {detail}"),
        _ => format!("Not connected: {error}"),
    }
}

pub const KNOWN_HOSTS_NOT_READ: &str = "an internal error stopped the reading of the file";

pub fn loading_known_hosts(path: &Path) -> String {
    format!(
        "Reading the trusted keys of servers. mRemoteX can connect as soon as this is done.\n\
         File: {}",
        path.display()
    )
}

pub fn known_hosts_unusable(error: &dyn Error, path: &Path) -> String {
    let mut reason = error.to_string();
    let mut source = error.source();
    while let Some(error) = source {
        reason = format!("{reason}: {error}");
        source = error.source();
    }
    format!(
        "mRemoteX does not connect, because it cannot check the keys of servers: {reason}.\n\
         File: {}\n\
         The file was left as it is. Repair it or move it away, then start mRemoteX again.",
        path.display()
    )
}

pub fn changed_key_advice(path: &Path) -> String {
    format!(
        "If you know why the key has changed: this prototype has no command to replace a key. \
         Close mRemoteX, remove the entry of the server from the file below and start mRemoteX \
         again.\n{}",
        path.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_is_a_short_commit() {
        let commit = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(build_name(Some(commit)), "0123456");
        assert_eq!(build_name(Some("")), "local build");
        assert_eq!(build_name(None), "local build");
        assert_eq!(window_title(), format!("mRemoteX ({})", build()));
    }

    #[test]
    fn the_system_line_shows_emulation() {
        assert_eq!(windows("10.0.1", "x64", "x64"), "Windows 10.0.1, x64");
        assert_eq!(
            windows("10.0.1", "ARM64", "x64"),
            "Windows 10.0.1, ARM64 (emulates x64 for this program)"
        );
        assert_eq!(
            windows("10.0.1", UNKNOWN_PROCESSOR, "x64"),
            "Windows 10.0.1, unknown processor"
        );
    }

    #[test]
    fn units_are_readable() {
        assert_eq!(percent(1.25), "125%");
        assert_eq!(seconds(Duration::from_millis(2505)), "2.50 s");
        assert_eq!(mb(1024 * 1024 * 3 / 2), "1.5 MB");
    }

    #[test]
    fn a_key_that_was_not_saved_is_not_a_refusal() {
        let path = Path::new("known_hosts.json");
        let refused = session_failed(&SshError::HostKeyRejected, path);
        assert_eq!(refused, "Not connected: the host key was not accepted");
        let not_saved = SshError::HostKeyNotSaved("disk full".into());
        let not_saved = session_failed(&not_saved, path);
        assert!(not_saved.contains("you accepted"), "{not_saved}");
        assert!(
            not_saved.ends_with("known_hosts.json: disk full"),
            "{not_saved}"
        );
    }
}
