//! Every user-visible string of the application lives here and in `strings/`, by topic.

mod agent_changes;
mod agent_setup;
mod agents;
mod alerts;
mod choose_session;
mod clipboard;
mod data;
mod host_keys;
mod import;
mod import_keys;
mod import_notes;
mod import_report;
mod links;
mod load_test;
mod local_shells;
mod login;
mod master;
mod new_session;
mod paste;
mod picture;
mod properties;
mod saving;
mod search;
mod session;
mod settings;
mod start;
mod tmux;
mod tree;
mod units;

use std::fmt::Display;

use mrx_term::GridSize;

pub use agent_changes::*;
pub use agent_setup::*;
pub use agents::*;
pub use alerts::*;
pub use choose_session::*;
pub use clipboard::*;
pub use data::*;
pub use host_keys::*;
pub use import::*;
pub use import_keys::*;
pub use import_notes::*;
pub use import_report::*;
pub use links::*;
pub use load_test::*;
pub use local_shells::*;
pub use login::*;
pub use master::*;
pub use new_session::*;
pub use paste::*;
pub use picture::*;
pub use properties::*;
pub use saving::*;
pub use search::*;
pub use session::*;
pub use settings::*;
pub use start::*;
pub use tmux::*;
pub use tree::*;
pub use units::*;

pub const APP_TITLE: &str = "mRemoteX";
pub const CANCEL: &str = "Cancel";
pub const CLOSE: &str = "Close";
pub const OK: &str = "OK";
pub const COPY_FAILED: &str = "Could not copy: another program is using the clipboard";
pub const KEY_ORDER_OFF: &str = "Keyboard order protection is off";

/// The version of this program and the commit that it was built from. Only GitHub Actions names the
/// commit.
pub fn build() -> String {
    build_name(option_env!("GITHUB_SHA"))
}

fn build_name(commit: Option<&str>) -> String {
    let short = commit.and_then(|commit| commit.get(..7));
    let version = env!("CARGO_PKG_VERSION");
    format!("{version} ({})", short.unwrap_or("local build"))
}

/// The tester has to say which build it was.
pub fn window_title() -> String {
    format!("{APP_TITLE} {}", build())
}

pub fn memory(private_bytes: u64, working_set: u64) -> String {
    let (private, working) = (mb(private_bytes), mb(working_set));
    format!("Private Bytes: {private}    Working Set: {working}")
}

pub fn memory_unknown(error: impl Display) -> String {
    format!("Memory: unknown ({error})")
}

pub fn numbers(memory: &str, tabs: usize, size: GridSize) -> String {
    format!("{memory}    Tabs: {tabs}    Grid: {}", grid(size))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_is_a_version_and_a_short_commit() {
        let commit = "0123456789abcdef0123456789abcdef01234567";
        let version = env!("CARGO_PKG_VERSION");
        let local = format!("{version} (local build)");
        assert_eq!(build_name(Some(commit)), format!("{version} (0123456)"));
        assert_eq!(build_name(Some("")), local);
        assert_eq!(build_name(None), local);
        assert_eq!(window_title(), format!("mRemoteX {}", build()));
    }
}
