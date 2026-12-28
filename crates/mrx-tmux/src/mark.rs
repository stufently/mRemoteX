//! What tells our output from everything else.

/// Begins and separates all that a script prints. It is new for every call, so neither a
/// name nor the greeting of a login shell can have it.
pub struct Mark(String);

impl Mark {
    pub fn new(random: [u8; 8]) -> Self {
        Self(format!("MRX{:016x}", u64::from_be_bytes(random)))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// The parts between the marks, without what a login shell has printed before.
    /// None: the script did not run.
    pub(crate) fn parts<'a>(&'a self, text: &'a str) -> Option<impl Iterator<Item = &'a str>> {
        let mut parts = text.split(self.as_str());
        parts.find(|part| *part == "BEGIN\n")?;
        Some(parts)
    }
}

/// The text of a part that begins with `kind` and is one line.
pub(crate) fn line<'a>(part: &'a str, kind: &str) -> Option<&'a str> {
    part.strip_prefix(kind)?.strip_suffix('\n')
}

/// Only digits: `parse` alone would also take a plus.
pub(crate) fn number<T: std::str::FromStr>(text: &str) -> Option<T> {
    let digits = text.bytes().all(|byte| byte.is_ascii_digit());
    digits.then(|| text.parse().ok())?
}
