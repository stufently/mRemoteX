//! `settings.json`: how the window looks and behaves. It is open with a master password too, so
//! nothing here may tell about a server, a user or a folder.

use std::io;
use std::ops::RangeInclusive;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::disk::{Disk, RealDisk, new_name};
use crate::error::FileError;
use crate::files::{from_json, to_json};
use crate::store::{Warning, free_name};

const NAME: &str = "settings.json";
const VERSION: u32 = 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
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
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::System,
            right_click_pastes: true,
            scrollback: 10_000,
            connect_timeout_secs: 15,
            window: None,
            tree_width: 280,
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

/// A new field also goes into the list of the test `settings_have_no_connection_data`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingsJson {
    version: u32,
    theme: ThemeChoice,
    right_click_pastes: bool,
    scrollback: u32,
    connect_timeout_secs: u16,
    window: Option<WindowPlace>,
    tree_width: u16,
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
        } = settings;
        Self {
            version: VERSION,
            theme,
            right_click_pastes,
            scrollback,
            connect_timeout_secs,
            window,
            tree_width,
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
        }
    }
}
