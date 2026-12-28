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

    /// Prints the mark also between the errors. `kind` names what follows.
    pub(crate) fn errors_begin(&self, kind: &str) -> String {
        format!("echo {}{kind} >&2", self.0)
    }

    /// Comes after the last call of tmux. What follows is not from tmux.
    pub(crate) fn errors_end(&self) -> String {
        self.errors_begin("END")
    }

    /// The errors between that mark and the next one. None: nobody knows whose errors these
    /// are. A login shell can write what looks like an error of tmux, also when it ends.
    pub(crate) fn errors<'a>(&self, text: &'a str, kind: &str) -> Option<&'a str> {
        let mut parts = text.split(self.as_str()).skip(1);
        let errors = parts.find_map(|part| part.strip_prefix(kind)?.strip_prefix('\n'))?;
        parts.next().map(|_| errors)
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
