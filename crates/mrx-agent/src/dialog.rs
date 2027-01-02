//! What an agent asks a person, read from the text of its screen. It says only what the person would
//! read there themselves, and never what the agent is doing: for that there are its reports.
//!
//! Anything that does not look exactly as in the samples of `tests/dialogs` is None: a dialog that is
//! cut, one that scrolls, or one of a version that nobody has looked at.

mod claude;
mod codex;
mod options;
mod qwen;

use std::fmt;

use mrx_core::Agent;

/// The dialog at the bottom of the screen.
#[derive(Clone, PartialEq, Eq)]
pub struct Dialog {
    pub kind: Kind,
    pub question: String,
    /// The command, or what is to be written and where. The lines are those of the screen.
    pub content: Vec<String>,
    /// False: what it is about stands outside of the dialog.
    pub is_whole: bool,
    /// From 1 on, in this order.
    pub options: Vec<Choice>,
    /// The last lines of the screen, from the start of the dialog on.
    pub region: Region,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// The agent wants to do something.
    Permission,
    /// It wants to know something.
    Question,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    /// What the agent says about it.
    pub note: String,
    /// It opens a field for a text instead of answering.
    pub is_text: bool,
}

/// The same lines at the bottom of the screen are the same dialog.
#[derive(Clone, PartialEq, Eq)]
pub struct Region {
    /// Without a line break at the end.
    pub text: String,
    /// A line below it that changes all the time does not count.
    pub has_spinner: bool,
}

/// Of Qwen, below its dialog. `mrx-tmux` looks for the same on the server.
const SPINNER: &str = " Waiting for user confirmation...";

/// Whether anybody has looked at the screens of this agent. Otherwise nothing there is understood.
pub fn can_read(agent: Agent) -> bool {
    match agent {
        Agent::Claude | Agent::Codex | Agent::Qwen => true,
        // The dialog of OpenCode has no numbers, and that of Antigravity was never seen.
        Agent::OpenCode | Agent::Antigravity => false,
    }
}

/// `screen`: all lines that are visible in the pane, none of them from the history.
pub fn parse(agent: Agent, screen: &str) -> Option<Dialog> {
    let has_spinner = agent == Agent::Qwen;
    let screen = without_end(screen, has_spinner);
    let lines: Vec<_> = screen.split('\n').collect();
    let (start, mut dialog) = match agent {
        Agent::Claude => claude::parse(&lines),
        Agent::Codex => codex::parse(&lines),
        Agent::Qwen => qwen::parse(&lines),
        Agent::OpenCode | Agent::Antigravity => None,
    }?;
    dialog.region = Region {
        text: lines[start..].join("\n"),
        has_spinner,
    };
    Some(dialog)
}

impl Region {
    /// Whether the screen still ends with it.
    pub fn is_at_the_end_of(&self, screen: &str) -> bool {
        let screen = without_end(screen, self.has_spinner);
        let above = screen.strip_suffix(&self.text);
        above.is_some_and(|above| above.is_empty() || above.ends_with('\n'))
    }
}

/// The screen without the empty lines below the text.
fn without_end(screen: &str, has_spinner: bool) -> &str {
    let screen = screen.trim_end_matches('\n');
    let (above, last) = screen.rsplit_once('\n').unwrap_or(("", screen));
    let is_spinner = last.strip_prefix("  ").is_some_and(|last| {
        let sign = last.strip_suffix(SPINNER);
        sign.is_some_and(|sign| !sign.contains(' '))
    });
    match has_spinner && is_spinner {
        true => above.trim_end_matches('\n'),
        false => screen,
    }
}

fn dialog(kind: Kind, question: String, content: Vec<String>, options: Vec<Choice>) -> Dialog {
    Dialog {
        kind,
        question,
        content,
        is_whole: true,
        options,
        region: Region {
            text: String::new(),
            has_spinner: false,
        },
    }
}

/// Without the empty lines at both ends.
fn trimmed<'a, 'b>(mut lines: &'b [&'a str]) -> &'b [&'a str] {
    while let [first, rest @ ..] = lines
        && first.is_empty()
    {
        lines = rest;
    }
    while let [rest @ .., last] = lines
        && last.is_empty()
    {
        lines = rest;
    }
    lines
}

/// The lines of one text, which the screen has wrapped. None: there is none, or it has a gap.
fn joined(lines: &[&str], inset: &str) -> Option<String> {
    let lines = trimmed(lines);
    let parts = lines.iter().map(|line| {
        let part = line.strip_prefix(inset)?;
        (!part.is_empty() && !part.starts_with(' ')).then_some(part)
    });
    let parts: Option<Vec<_>> = parts.collect();
    parts
        .filter(|parts| !parts.is_empty())
        .map(|parts| parts.join(" "))
}

/// The lines without what all of them begin with.
fn without_inset(lines: &[&str]) -> Vec<String> {
    let lines = trimmed(lines);
    let spaces = |line: &&str| line.len() - line.trim_start_matches(' ').len();
    let used = lines.iter().filter(|line| !line.is_empty());
    let inset = used.map(spaces).min().unwrap_or_default();
    let lines = lines
        .iter()
        .map(|line| line.get(inset..).unwrap_or_default());
    lines.map(str::to_owned).collect()
}

/// A line of nothing but this sign, from the first column on.
fn is_rule(line: &str, sign: char) -> bool {
    line.chars().count() >= 10 && line.chars().all(|c| c == sign)
}

// Without the text: a command can have a password in it.

impl fmt::Debug for Dialog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Dialog ({:?}, {} options)",
            self.kind,
            self.options.len()
        )
    }
}

impl fmt::Debug for Choice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Choice")
    }
}

impl fmt::Debug for Region {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Region ({} bytes)", self.text.len())
    }
}
