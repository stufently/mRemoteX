//! The text that "Copy report" puts on the clipboard. No field can hold an
//! address, a user name or a tab title.

use std::fmt::{self, Display, Formatter};
use std::time::Duration;

use mrx_term::GridSize;

use crate::alerts::{Permission, Told};
use crate::strings;

pub struct Report {
    pub build: String,
    pub system: String,
    pub scale: f32,
    pub grid: GridSize,
    /// Scrollback and size of the terminal in each connected tab.
    pub connected: Vec<(usize, GridSize)>,
    pub private_bytes: Option<u64>,
    pub taskbar: Taskbar,
    pub notified: Notified,
    pub flood: Option<FloodReport>,
}

/// The number of agents that wait on the taskbar button.
pub struct Taskbar {
    pub waiting: usize,
    pub told: Told,
    pub new_buttons: u32,
}

/// The notifications since the start.
pub struct Notified {
    /// How many Windows was asked to show. It does not say if it has.
    pub asked: u32,
    pub clicks: u32,
    pub permission: Permission,
}

/// Do the numbers come from a flood that ran for its whole time?
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Validity {
    NotYet,
    Valid,
    NoControlLine,
    TooShort,
    /// The control line came, but not after the lines of `yes`.
    NotTheFlood,
}

pub struct FloodReport {
    pub validity: Validity,
    pub running: bool,
    pub seconds: u64,
    pub memory_before: u64,
    pub memory_max: u64,
    pub memory_after: Option<u64>,
    pub bytes: u64,
    pub longest_pause: Duration,
    pub control_line: bool,
}

impl Display for Report {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        use strings::report as text;

        let mut line = |name: &str, value: String| writeln!(f, "{name}: {value}");
        let or_none = |value: Option<String>| value.unwrap_or_else(|| text::NONE.to_owned());
        let widths = || self.connected.iter().map(|(_, size)| size.cols);

        line(text::BUILD, self.build.clone())?;
        line(text::SYSTEM, self.system.clone())?;
        line(text::SCALE, strings::percent(self.scale))?;
        line(text::GRID, strings::grid(self.grid))?;
        line(text::CONNECTED, self.connected.len().to_string())?;
        let shortest = self.connected.iter().map(|(history, _)| history).min();
        line(text::SCROLLBACK, or_none(shortest.map(usize::to_string)))?;
        let narrowest = widths().min().map(|cols| cols.to_string());
        line(text::NARROWEST, or_none(narrowest))?;
        let widest = widths().max().map(|cols| cols.to_string());
        line(text::WIDEST, or_none(widest))?;
        line(text::PRIVATE, or_none(self.private_bytes.map(strings::mb)))?;
        line(text::TASKBAR, strings::taskbar(&self.taskbar))?;
        line(text::NOTIFIED, strings::notified(&self.notified))?;

        let Some(flood) = &self.flood else {
            return line(text::FLOOD, text::NONE.to_owned());
        };
        let state = strings::flood_state(flood.running, flood.seconds);
        line(text::FLOOD, state)?;
        line(
            text::FLOOD_VALID,
            strings::flood_validity(flood.validity).to_owned(),
        )?;
        line(text::FLOOD_BEFORE, strings::mb(flood.memory_before))?;
        line(text::FLOOD_MAX, strings::mb(flood.memory_max))?;
        let after = flood.memory_after.map(strings::mb);
        let after = after.unwrap_or_else(|| text::NOT_YET.to_owned());
        line(text::FLOOD_AFTER, after)?;
        line(text::FLOOD_OUTPUT, strings::mb(flood.bytes))?;
        line(text::FLOOD_PAUSE, strings::seconds(flood.longest_pause))?;
        let control = match (flood.control_line, flood.running) {
            (true, _) => text::YES,
            (false, true) => text::NOT_YET,
            (false, false) => text::NO,
        };
        line(text::FLOOD_CONTROL, control.to_owned())
    }
}
