//! Shows a session in a terminal.

use crate::mark::number;
use crate::pane::PaneTarget;
use crate::script::PATH;
use crate::{Mark, SessionKey, Version};

/// The most that a login shell may write before our line.
const MAX_BEFORE: usize = 4096;
/// tmux begins with another screen. Nothing of ours comes after that.
const SCREEN: &[u8] = b"\x1b[?1049h";

/// A line for the login shell in a PTY. It has nothing but constants and numbers, so it means
/// the same in every shell. `attach-session` alone would start tmux and could take another
/// session; `if-shell` does neither. When the session is gone, the command ends at once
/// with 0: only a poll tells that from a client that was detached. With a pane that one comes to
/// the front first, for all clients of the session. If it is gone, the session is shown as it is.
///
/// tmux drops what the terminal has not sent yet, so the first line needs a moment before it.
pub fn command(
    key: &SessionKey,
    pane: Option<PaneTarget>,
    version: &Version,
    mark: &Mark,
) -> String {
    let n = mark.as_str();
    let colors = if version.takes_features() {
        " -T RGB"
    } else {
        ""
    };
    let (target, condition) = (key.target(), key.condition());
    let (mut before, mut words) = (String::new(), String::new());
    if let Some(pane) = pane {
        let pane = pane.switch(key);
        before = r#"if-shell -F -t "$5" "$6" "$7" ";" if-shell -F -t "$5" "$8" "$9" ";" "#.into();
        words = [
            pane.window,
            pane.is_behind,
            pane.select_pane,
            pane.is_there,
            pane.select_window,
        ]
        .map(|word| format!(" '{word}'"))
        .concat();
    }
    format!(
        "exec /bin/sh -c '{PATH}; printf \"{n}%s\\n\" \"$$\"; sleep 0.1; \
         exec tmux -u{colors} {before}if-shell -F -t \"$1\" \"$2\" \"$3\" \"$4\"' \
         mrx '{target}' '{condition}' 'attach-session -t {target}' 'display-message -p \"\"'{words}"
    )
}

/// Takes the first line out of the output of the command: it is not for the screen.
pub struct FirstLine {
    mark: String,
    held: Vec<u8>,
}

impl FirstLine {
    pub fn new(mark: &Mark) -> Self {
        Self {
            mark: mark.as_str().to_owned(),
            held: Vec::new(),
        }
    }

    /// None: more output is needed. Then, once, the process of our client and the output after
    /// the line; the greeting of a login shell before it is dropped. If tmux begins without the
    /// line, or it is not in the first 4 KB, the process is not known and all output is given
    /// back.
    pub fn feed(&mut self, output: &[u8]) -> Option<(Option<u32>, Vec<u8>)> {
        self.held.extend_from_slice(output);
        let first = &self.held[..self.held.len().min(MAX_BEFORE)];
        let screen = first.windows(SCREEN.len()).position(|part| part == SCREEN);
        let first = &first[..screen.unwrap_or(first.len())];
        if let Some((pid, end)) = find(first, self.mark.as_bytes()) {
            let rest = self.held.split_off(end);
            self.held.clear();
            return Some((Some(pid), rest));
        }
        (screen.is_some() || self.held.len() >= MAX_BEFORE)
            .then(|| (None, std::mem::take(&mut self.held)))
    }

    /// What was held back, for a command that has ended without the line: it says why.
    pub fn into_held(self) -> Vec<u8> {
        self.held
    }
}

/// The number after the mark and the end of its line. A shell that repeats its commands also
/// writes the mark, but without a number.
fn find(output: &[u8], mark: &[u8]) -> Option<(u32, usize)> {
    let starts = output.windows(mark.len()).enumerate();
    starts
        .filter(|(_, part)| *part == mark)
        .find_map(|(start, _)| {
            let start = start + mark.len();
            let length = output[start..].iter().position(|byte| *byte == b'\n')?;
            let line = std::str::from_utf8(&output[start..start + length]).ok()?;
            let pid = number(line.strip_suffix('\r').unwrap_or(line))?;
            Some((pid, start + length + 1))
        })
}
