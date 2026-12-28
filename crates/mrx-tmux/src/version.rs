//! The version of tmux on the server.

use crate::mark::number;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
}

impl Version {
    const OLDEST: Self = Self { major: 3, minor: 0 };

    /// Reads what `tmux -V` prints: "tmux 3.6a", "tmux next-3.9". A name without a number, as
    /// OpenBSD and a build from git have it, counts as the oldest supported version. None: this
    /// is no version.
    pub(crate) fn read(text: &str) -> Option<Self> {
        let text = text.strip_prefix("tmux ")?;
        let (next, text) = match text.strip_prefix("next-") {
            Some(text) => (true, text),
            None => (false, text),
        };
        let known = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-');
        if !text.chars().all(known) {
            return None;
        }
        if !next && text.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return Some(Self::OLDEST);
        }
        let (major, rest) = text.split_once('.')?;
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        Some(Self {
            major: number(major)?,
            minor: number(&rest[..digits])?,
        })
    }

    pub(crate) fn is_supported(self) -> bool {
        self >= Self::OLDEST
    }

    /// Whether `tmux -T RGB` turns on all colors. Before 3.2 it is an error, and 3.2 was not
    /// tried.
    pub(crate) fn takes_features(self) -> bool {
        self >= Self { major: 3, minor: 3 }
    }
}
