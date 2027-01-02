//! `settings.json`: how the window looks and behaves. It is open with a master password too, so
//! nothing here may tell about a server, a user or a folder.

mod json;

use std::io;
use std::ops::RangeInclusive;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::disk::{Disk, RealDisk, new_name};
use crate::error::FileError;
use crate::files::{from_json, to_json};
use crate::store::{Warning, free_name};
use json::SettingsJson;

const NAME: &str = "settings.json";
const VERSION: u32 = 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    /// Not "system": that was in every file up to test.18, also if nobody had chosen it.
    #[serde(rename = "windows")]
    System,
    Light,
    #[serde(alias = "system")]
    Dark,
}

/// What a double click on a server in the tree does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DoubleClick {
    /// Opens a new shell.
    #[default]
    Shell,
    /// Shows the sessions of tmux there first.
    Sessions,
}

impl DoubleClick {
    fn is_shell(&self) -> bool {
        *self == Self::Shell
    }
}

/// Where the window was, in the pixels of GPUI. If it is maximized: where it goes afterwards.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Settings {
    pub theme: ThemeChoice,
    pub right_click_pastes: bool,
    /// Lines above the visible part of a terminal.
    pub scrollback: u32,
    pub connect_timeout_secs: u16,
    pub window: Option<WindowPlace>,
    pub tree_width: u16,
    pub double_click: DoubleClick,
    /// Of Windows, about what a person does not see: first of all an agent that waits.
    pub notifications: bool,
    /// Also when an agent has finished. Counts only with `notifications`, like the next one.
    pub notify_ended: bool,
    /// Also what programs in the terminals say.
    pub notify_messages: bool,
    /// With the text of the agent: its question or its last answer. For that its screen is read.
    pub notify_text: bool,
    /// With buttons that answer the question. Counts only with `notify_text`: nobody answers unseen.
    pub notify_answer: bool,
    /// The tree and the properties.
    pub side_hidden: bool,
    /// Only the properties, for a tree as high as the window.
    pub properties_hidden: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::Dark,
            right_click_pastes: true,
            scrollback: 10_000,
            connect_timeout_secs: 15,
            window: None,
            tree_width: 280,
            double_click: DoubleClick::Shell,
            notifications: true,
            notify_ended: true,
            notify_messages: true,
            notify_text: true,
            notify_answer: true,
            side_hidden: false,
            properties_hidden: false,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("settings.json is from a newer version of the program (format {version})")]
    Newer { version: u32 },
    #[error("settings.json cannot be written: {0}")]
    Io(#[from] io::Error),
}

impl Settings {
    pub const SCROLLBACK: RangeInclusive<u32> = 100..=100_000;
    pub const CONNECT_TIMEOUT_SECS: RangeInclusive<u16> = 1..=600;
    pub const TREE_WIDTH: RangeInclusive<u16> = 200..=600;

    fn limited(mut self) -> Self {
        self.scrollback = limit(self.scrollback, Self::SCROLLBACK);
        self.connect_timeout_secs = limit(self.connect_timeout_secs, Self::CONNECT_TIMEOUT_SECS);
        self.tree_width = limit(self.tree_width, Self::TREE_WIDTH);
        self
    }
}

fn limit<T: Ord + Copy>(value: T, range: RangeInclusive<T>) -> T {
    value.clamp(*range.start(), *range.end())
}

enum Found {
    Nothing,
    Good(Settings),
    Damaged,
    Newer { version: u32 },
}

/// Changes nothing on the disk, whatever is there.
pub fn load_settings(dir: &Path) -> (Settings, Option<Warning>) {
    let warning = match find(&RealDisk::new(dir)) {
        Ok(Found::Good(settings)) => return (settings.limited(), None),
        Ok(Found::Nothing) => None,
        Ok(Found::Damaged) => Some(Warning::SettingsDamaged),
        Ok(Found::Newer { .. }) => Some(Warning::SettingsNewer),
        Err(error) => Some(Warning::SettingsUnreadable(error.to_string())),
    };
    (Settings::default(), warning)
}

/// Only for the program that has the lock of the folder. Looks at the file first: a damaged one
/// is kept as `settings.json.damaged-<time>`, and one that this program does not understand or
/// cannot read stays where it is.
pub fn save_settings(dir: &Path, settings: &Settings) -> Result<(), SettingsError> {
    let json = to_json(&SettingsJson::from(settings.clone().limited()))?;
    let mut disk = RealDisk::new(dir);
    match find(&disk)? {
        Found::Nothing | Found::Good(_) => {}
        Found::Damaged => {
            let kept = free_name(&disk, NAME, "damaged")?;
            disk.rename(NAME, &kept)?;
        }
        Found::Newer { version } => return Err(SettingsError::Newer { version }),
    }
    disk.write_new(NAME, &json)?;
    disk.rename(&new_name(NAME), NAME)?;
    disk.sync_dir()?;
    Ok(())
}

fn find(disk: &dyn Disk) -> io::Result<Found> {
    let json = match disk.read(NAME) {
        Err(error) if error.kind() == io::ErrorKind::FileTooLarge => return Ok(Found::Damaged),
        found => found?,
    };
    let Some(json) = json else {
        return Ok(Found::Nothing);
    };
    Ok(match from_json::<SettingsJson>(&json, VERSION) {
        Ok(settings) => Found::Good(settings.into()),
        Err(FileError::Damaged(_)) => Found::Damaged,
        Err(FileError::Newer { version }) => Found::Newer { version },
    })
}
