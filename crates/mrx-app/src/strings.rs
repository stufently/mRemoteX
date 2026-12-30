//! Every user-visible string of the application lives here and in `strings/`, by topic.

#[allow(dead_code)]
mod agent_changes;
#[allow(dead_code)]
mod agent_setup;
mod agents;
mod choose_session;
mod clipboard;
mod data;
mod host_keys;
mod import;
mod import_keys;
mod import_notes;
mod import_report;
mod load_test;
mod local_shells;
mod login;
mod master;
mod new_session;
mod paste;
mod properties;
mod saving;
mod session;
mod settings;
mod start;
mod tmux;
mod tree;
mod units;

use std::fmt::Display;

use mrx_term::GridSize;

#[allow(unused_imports)]
pub use agent_changes::*;
pub use agent_setup::*;
pub use agents::*;
pub use choose_session::*;
pub use clipboard::*;
pub use data::*;
pub use host_keys::*;
pub use import::*;
pub use import_keys::*;
pub use import_notes::*;
pub use import_report::*;
pub use load_test::*;
pub use local_shells::*;
pub use login::*;
pub use master::*;
pub use new_session::*;
pub use paste::*;
pub use properties::*;
pub use saving::*;
pub use session::*;
pub use settings::*;
pub use start::*;
pub use tmux::*;
pub use tree::*;
pub use units::*;

pub const APP_TITLE: &str = "mRemoteX";
pub const CANCEL: &str = "Cancel";
pub const CLOSE: &str = "Close";
pub const COPY_FAILED: &str = "Could not copy: another program is using the clipboard";
pub const KEY_ORDER_OFF: &str = "Keyboard order protection is off";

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
}
