//! The load test and its report.

use super::mb;
use crate::alerts::{Outcome, Permission, Told};
use crate::load_test::{Notified, Taskbar, Validity};

pub const LOAD_TEST: &str = "Load test";
pub const LOAD_TEST_WARNING: &str = "Load test types commands into the shells of your tabs: \
    Fill scrollback in every connected tab, Flood in the active one. Both end by themselves.";
pub const FILL_SCROLLBACK: &str = "Fill scrollback (all connected tabs)";
pub const FLOOD: &str = "Flood active tab 60 s";
pub const COPY_REPORT: &str = "Copy report";
pub const REPORT_COPIED: &str =
    "The report is on the clipboard. It has no addresses or user names.";

/// The labels of the load test report.
pub mod report {
    pub const BUILD: &str = "Build";
    pub const SYSTEM: &str = "System";
    pub const SCALE: &str = "Display scale";
    pub const GRID: &str = "Grid";
    pub const CONNECTED: &str = "Connected tabs";
    pub const SCROLLBACK: &str = "Shortest scrollback (lines)";
    pub const NARROWEST: &str = "Narrowest terminal (columns)";
    pub const WIDEST: &str = "Widest terminal (columns)";
    pub const PRIVATE: &str = "Private Bytes now";
    pub const TASKBAR: &str = "Taskbar number";
    pub const NOTIFIED: &str = "Notifications";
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

/// Everything that tells why the number is not there. Only numbers: no agent and no server.
pub fn taskbar(taskbar: &Taskbar) -> String {
    let Told {
        count,
        outcome,
        calls,
    } = taskbar.told;
    let last = match outcome {
        Outcome::NeverAsked => "never set".to_owned(),
        Outcome::Shown => format!("last set to {count}, accepted"),
        Outcome::NoWindow => format!("last set to {count}, but there was no window"),
        Outcome::Failed(code) => format!("last set to {count}, error 0x{code:08X}"),
    };
    let (waiting, buttons) = (taskbar.waiting, taskbar.new_buttons);
    format!("waiting agents {waiting}; {last}; calls {calls}; new buttons {buttons}")
}

/// Everything that tells why a notification does not come. No names and no texts.
pub fn notified(notified: &Notified) -> String {
    let says = match notified.permission {
        Permission::Unasked => "has not answered".to_owned(),
        Permission::Given => "says enabled".to_owned(),
        Permission::OffForUser => "says disabled for the user".to_owned(),
        Permission::OffForProgram => "says disabled for this program".to_owned(),
        Permission::OffByPolicy => "says disabled by policy".to_owned(),
        Permission::OffByManifest => "says disabled by the manifest".to_owned(),
        Permission::Unknown(code) => format!("does not know: 0x{code:08X}"),
    };
    let (asked, clicks) = (notified.asked, notified.clicks);
    format!("asked Windows to show {asked}; clicks {clicks}; Windows {says}")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_taskbar_line_says_how_the_last_call_has_ended() {
        for (outcome, text) in [
            (Outcome::NeverAsked, "never set"),
            (Outcome::Shown, "last set to 4, accepted"),
            (Outcome::NoWindow, "last set to 4, but there was no window"),
            (
                // As Windows writes it.
                Outcome::Failed(0x8000_4005_u32.cast_signed()),
                "last set to 4, error 0x80004005",
            ),
        ] {
            let told = Told {
                count: 4,
                outcome,
                calls: 2,
            };
            let line = taskbar(&Taskbar {
                waiting: 5,
                told,
                new_buttons: 1,
            });
            let expected = format!("waiting agents 5; {text}; calls 2; new buttons 1");
            assert_eq!(line, expected);
        }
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
}
