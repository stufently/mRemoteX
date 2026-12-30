//! The window that tries what Windows does with alerts. It goes away with `probe.rs`.

use crate::probe::{Problem, Setting};

pub const PROBE: &str = "mRemoteX probe";
pub const PROBE_NOTE: &str = "This window only tries alerts, the number on the taskbar button and \
    a list of changes. It connects to nothing and reads none of your servers.";
pub const PROBE_ALERTS: &str = "Alerts";
pub const PROBE_TASKBAR: &str = "Taskbar button";
pub const PROBE_WINDOWS: &str = "Windows";
pub const PROBE_JOURNAL: &str = "What has happened, the newest first";
pub const ALERT_NOW: &str = "Alert now";
pub const ALERT_LATER: &str = "Alert in 10 s";
pub const TAKE_ALERTS_AWAY: &str = "Take alerts away";
pub const NUMBER_3: &str = "Number 3";
pub const NUMBER_12: &str = "Number 12";
pub const NO_NUMBER: &str = "No number";
pub const FLASH: &str = "Flash in 5 s";
pub const SHOW_SETTING: &str = "Show Setting";
pub const SHOW_CHANGES: &str = "Show changes";
pub const USE_ACTIVATOR: &str = "Write an empty CustomActivator to the registry";
pub const CLEAN_REGISTRY: &str = "Remove from registry";
pub const COPY_RESULT: &str = "Copy result";
pub const RESULT_COPIED: &str =
    "The result is on the clipboard. It has no names, addresses or folders.";
pub const PROBE_CLEANED: &str =
    "Removed from the registry. Start the probe again before you try more alerts.";
pub const CHANGES_TITLE: &str = "Changes for Claude (a sample, nothing is written)";

pub const ALERT_TITLE: &str = "Claude is waiting";
pub const ALERTS_TAKEN_AWAY: &str = "Alerts taken away";
pub const FLASH_COMES: &str = "The button flashes in 5 s: go to another window";
pub const FLASHED: &str = "Asked Windows to flash the button once";
pub const NO_FLASH: &str = "No flash: this window was active";

/// The labels of the result.
pub mod probe_report {
    pub const TITLE: &str = "mRemoteX probe of alerts";
    pub const BUILD: &str = "Build";
    pub const SYSTEM: &str = "System";
    pub const SCALE: &str = "Display scale";
    pub const SETTING: &str = "Setting";
    pub const ACTIVATOR: &str = "CustomActivator";
    pub const JOURNAL: &str = "Journal";
}

pub fn alert_text(number: u32) -> String {
    format!("billing on web-01 (alert {number})")
}

pub fn on_or_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

fn yes_or_no(yes: bool) -> &'static str {
    if yes { "yes" } else { "no" }
}

pub fn alert_comes(number: u32, seconds: u64) -> String {
    format!("Alert {number} comes in {seconds} s")
}

/// GPUI does not say if Windows has shown it.
pub fn alert_sent(number: u32, activator: bool, active: bool) -> String {
    format!(
        "Alert {number} given to Windows. CustomActivator: {}. Window active: {}",
        on_or_off(activator),
        yes_or_no(active)
    )
}

pub fn alerts_kept(number: u32, kept: Result<u32, Problem>) -> String {
    match kept {
        Ok(kept) => format!("Some time after alert {number} Windows keeps {kept} of our alerts"),
        Err(error) => format!("Some time after alert {number}: no list of alerts: {error}"),
    }
}

pub fn alert_dropped(number: u32) -> String {
    format!("Alert {number} not sent: the registry is clean")
}

/// `alert` is what stands after the name of our alerts.
pub fn alert_clicked(alert: &str, active: bool) -> String {
    let active = yes_or_no(active);
    format!("CLICK on alert {alert}. Window active before it: {active}")
}

pub fn in_front(front: bool) -> String {
    format!(
        "One second after the click. Window in front: {}",
        yes_or_no(front)
    )
}

pub fn number_waiting(number: u32) -> String {
    format!("{number} agents are waiting")
}

pub fn number_set(number: Option<u32>, result: Result<(), Problem>) -> String {
    let what = match number {
        Some(number) => format!("Number {number} on the button"),
        None => "No number on the button".to_owned(),
    };
    done_or_error(&what, result)
}

pub fn activator_set(on: bool, result: Result<(), Problem>) -> String {
    let what = format!("CustomActivator in the registry: {}", on_or_off(on));
    done_or_error(&what, result)
}

pub fn not_cleaned(error: &Problem) -> String {
    format!("ERROR. Not removed from the registry: {error}")
}

fn done_or_error(what: &str, result: Result<(), Problem>) -> String {
    match result {
        Ok(()) => format!("{what}: done"),
        Err(error) => format!("ERROR. {what}: {error}"),
    }
}

/// `posted`: the message came through the queue, where the program can already see it.
pub fn button_created(posted: bool) -> String {
    let way = if posted { "posted" } else { "sent" };
    format!("TaskbarButtonCreated came ({way})")
}

pub fn probe_title() -> String {
    format!("{PROBE} ({})", super::build())
}

/// What Windows says about the user, in its own order.
pub mod user_state {
    pub const NOT_PRESENT: &str = "not present";
    pub const BUSY: &str = "busy";
    pub const GAME: &str = "game in full screen";
    pub const PRESENTATION: &str = "presentation";
    pub const ACCEPTS: &str = "accepts notifications";
    pub const QUIET_TIME: &str = "quiet time";
    pub const APP: &str = "app in full screen";
}

pub const ANOTHER_VALUE: &str = "another value";
pub const NOT_WATCHING: &str = "no news about the taskbar button will come";

pub fn setting(setting: &Setting) -> String {
    let (app, user) = (or_unknown(&setting.app), or_unknown(&setting.user));
    format!("{app}; state of the user: {user}")
}

pub fn setting_now(setting: &Setting) -> String {
    format!("Setting: {}", self::setting(setting))
}

fn or_unknown(name: &Result<&'static str, Problem>) -> String {
    match name {
        Ok(name) => (*name).to_owned(),
        Err(why) => format!("unknown ({why})"),
    }
}

/// Instead of a message that names a file or a folder. `code` is the number of the error.
pub fn problem_with_path(code: Option<&str>) -> String {
    let code = code.map(|code| format!(" ({code})")).unwrap_or_default();
    format!("an error with the name of a file, which is left out{code}")
}

pub fn windows_error(text: &Problem) -> String {
    format!("ERROR from Windows: {text}")
}

pub fn journal_line(seconds: u64, text: &str) -> String {
    format!("+{seconds} s  {text}")
}
