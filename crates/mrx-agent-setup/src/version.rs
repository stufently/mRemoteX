//! What `<agent> --version` prints.

use mrx_agent::hook::events::{self, Version};
use mrx_core::Agent;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Installed {
    pub version: Version,
    /// Comes before the release with the same numbers.
    pub is_preview: bool,
}

impl Installed {
    /// The first word that is a version, whatever is around it: `2.1.358 (Claude Code)`,
    /// `codex-cli 0.180.0`, `opencode v2.7.0`.
    pub fn read(text: &str) -> Option<Self> {
        text.split_whitespace().find_map(word)
    }

    /// Nothing is set up for it: an event that it does not know would disturb it.
    pub fn is_too_old(self, agent: Agent) -> bool {
        let oldest = events::oldest(agent);
        self.version < oldest || (self.is_preview && self.version == oldest)
    }
}

fn word(word: &str) -> Option<Installed> {
    let word = word.strip_prefix('v').unwrap_or(word);
    // The part after a plus says only how it was built.
    let word = word.split('+').next()?;
    let (numbers, preview) = match word.split_once('-') {
        Some((numbers, preview)) => (numbers, Some(preview)),
        None => (word, None),
    };
    if preview == Some("") {
        return None;
    }
    let mut numbers = numbers.split('.').map(number);
    let version = Version {
        major: numbers.next()??,
        minor: numbers.next()??,
        patch: numbers.next()??,
    };
    let installed = Installed {
        version,
        is_preview: preview.is_some(),
    };
    numbers.next().is_none().then_some(installed)
}

/// Only digits: `parse` alone would also take a plus.
fn number(text: &str) -> Option<u32> {
    let digits = text.bytes().all(|byte| byte.is_ascii_digit());
    digits.then(|| text.parse().ok())?
}
