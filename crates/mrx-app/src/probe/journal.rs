//! What has happened in the probe, and the text that the tester sends. It has only texts of this
//! program and errors of Windows: no name, address or folder.

use std::fmt::Write as _;
use std::time::Instant;

use super::system::Setting;
use crate::strings::{self, probe_report as text};

/// The oldest lines go first.
const MOST_LINES: usize = 500;

pub struct Journal {
    start: Instant,
    lines: Vec<String>,
}

/// What stands above the journal.
pub struct Facts {
    pub system: String,
    pub scale: f32,
    pub setting: Setting,
    pub activator: bool,
}

impl Journal {
    pub fn new(start: Instant) -> Self {
        Self {
            start,
            lines: Vec::new(),
        }
    }

    pub fn add(&mut self, now: Instant, text: &str) {
        let seconds = now.saturating_duration_since(self.start).as_secs();
        if self.lines.len() == MOST_LINES {
            self.lines.remove(0);
        }
        self.lines.push(strings::journal_line(seconds, text));
    }

    pub fn newest_first(&self) -> String {
        let lines: Vec<&str> = self.lines.iter().rev().map(String::as_str).collect();
        lines.join("\n")
    }

    pub fn report(&self, facts: &Facts) -> String {
        let mut report = format!("{}\n", text::TITLE);
        for (name, value) in [
            (text::BUILD, strings::build()),
            (text::SYSTEM, facts.system.clone()),
            (text::SCALE, strings::percent(facts.scale)),
            (text::SETTING, strings::setting(&facts.setting)),
            (
                text::ACTIVATOR,
                strings::on_or_off(facts.activator).to_owned(),
            ),
        ] {
            let _ = writeln!(report, "{name}: {value}");
        }
        let _ = writeln!(report, "{}:", text::JOURNAL);
        for line in &self.lines {
            let _ = writeln!(report, "{line}");
        }
        report
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_long_journal_keeps_the_newest_lines() {
        let start = Instant::now();
        let mut journal = Journal::new(start);
        for second in 0..=MOST_LINES as u64 {
            journal.add(start + Duration::from_secs(second), "x");
        }
        let shown = journal.newest_first();
        assert!(shown.starts_with("+500 s  x\n+499 s  x\n"), "{shown}");
        assert!(shown.ends_with("\n+1 s  x"), "{shown}");
    }
}
