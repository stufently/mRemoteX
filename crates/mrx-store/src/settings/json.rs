//! What the file has.

use serde::{Deserialize, Serialize};

use super::{DoubleClick, Settings, ThemeChoice, VERSION, WindowPlace};

/// A new field also goes into the list of the test `settings_have_no_connection_data`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SettingsJson {
    version: u32,
    theme: ThemeChoice,
    right_click_pastes: bool,
    scrollback: u32,
    connect_timeout_secs: u16,
    window: Option<WindowPlace>,
    tree_width: u16,
    /// An older program refuses a file with this name, so it is there only if it is needed.
    #[serde(default, skip_serializing_if = "DoubleClick::is_shell")]
    double_click: DoubleClick,
    /// As above.
    #[serde(default = "on", skip_serializing_if = "is_on")]
    notifications: bool,
    /// As above.
    #[serde(default = "on", skip_serializing_if = "is_on")]
    notify_ended: bool,
    /// As above.
    #[serde(default = "on", skip_serializing_if = "is_on")]
    notify_messages: bool,
    /// As above.
    #[serde(default = "on", skip_serializing_if = "is_on")]
    notify_text: bool,
    /// As above.
    #[serde(default = "on", skip_serializing_if = "is_on")]
    notify_answer: bool,
    /// As above.
    #[serde(default, skip_serializing_if = "is_off")]
    side_hidden: bool,
    /// As above.
    #[serde(default, skip_serializing_if = "is_off")]
    properties_hidden: bool,
}

fn is_off(on: &bool) -> bool {
    !on
}

fn on() -> bool {
    true
}

fn is_on(on: &bool) -> bool {
    *on
}

impl From<Settings> for SettingsJson {
    fn from(settings: Settings) -> Self {
        // By name: a new field must not be forgotten.
        let Settings {
            theme,
            right_click_pastes,
            scrollback,
            connect_timeout_secs,
            window,
            tree_width,
            double_click,
            notifications,
            notify_ended,
            notify_messages,
            notify_text,
            notify_answer,
            side_hidden,
            properties_hidden,
        } = settings;
        Self {
            version: VERSION,
            theme,
            right_click_pastes,
            scrollback,
            connect_timeout_secs,
            window,
            tree_width,
            double_click,
            notifications,
            notify_ended,
            notify_messages,
            notify_text,
            notify_answer,
            side_hidden,
            properties_hidden,
        }
    }
}

impl From<SettingsJson> for Settings {
    fn from(file: SettingsJson) -> Self {
        Self {
            theme: file.theme,
            right_click_pastes: file.right_click_pastes,
            scrollback: file.scrollback,
            connect_timeout_secs: file.connect_timeout_secs,
            window: file.window,
            tree_width: file.tree_width,
            double_click: file.double_click,
            notifications: file.notifications,
            notify_ended: file.notify_ended,
            notify_messages: file.notify_messages,
            notify_text: file.notify_text,
            notify_answer: file.notify_answer,
            side_hidden: file.side_hidden,
            properties_hidden: file.properties_hidden,
        }
    }
}
