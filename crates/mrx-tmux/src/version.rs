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
    /// OpenBSD and a build from git have it, counts as the oldest supported version.
    pub(crate) fn read(text: &str) -> Option<Self> {
        let text = text.strip_prefix("tmux ")?;
        let text = text.strip_prefix("next-").unwrap_or(text);
        let Some((major, rest)) = text.split_once('.') else {
            return Some(Self::OLDEST);
        };
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let numbers = number(major).zip(number(&rest[..digits]));
        Some(numbers.map_or(Self::OLDEST, |(major, minor)| Self { major, minor }))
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
