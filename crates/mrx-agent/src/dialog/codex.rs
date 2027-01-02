//! Codex. It has no rule over its dialog, and a command stands as deep as the words of the program:
//! so the first line must be there only once.

use super::options::{Found, Look, permissions};
use super::{Choice, Dialog, Kind, dialog, joined, trimmed, without_inset};

const PERMISSION: Look = Look {
    inset: "",
    marker: '›',
};
const QUESTION: Look = Look {
    inset: "  ",
    marker: '›',
};
const RUN: &str = "  Would you like to run the following command?";
const EDIT: &str = "  Would you like to make the following edits?";
const PERMISSION_END: &str = "  Press enter to confirm or esc to cancel";
const QUESTION_END: &str = "  tab to add notes | enter to submit answer | esc to interrupt";
const ONE_QUESTION: &str = "  Question 1/1 (1 unanswered)";
const NO_ANSWER: &str = "None of the above";

/// The dialog and its first line.
pub fn parse(lines: &[&str]) -> Option<(usize, Dialog)> {
    let (last, above) = lines.split_last()?;
    match *last {
        PERMISSION_END => permission(above),
        QUESTION_END => question(above),
        _ => None,
    }
}

fn only(lines: &[&str], is_it: impl Fn(&str) -> bool) -> Option<usize> {
    let mut found = (0..lines.len()).filter(|index| is_it(lines[*index]));
    found.next().filter(|_| found.next().is_none())
}

fn permission(lines: &[&str]) -> Option<(usize, Dialog)> {
    let start = only(lines, |line| line == RUN || line == EDIT)?;
    let inside = trimmed(&lines[start + 1..]);
    let (first, options) = PERMISSION.read(inside)?;
    let (gap, above) = inside[..first].split_last()?;
    // A command that is too long has a line here that says so.
    if !gap.is_empty() || above.iter().any(|line| is_cut(line)) {
        return None;
    }
    let is_command = lines[start] == RUN;
    let content = match is_command {
        true => command(above)?,
        false => without_inset(above),
    };
    let question = lines[start].trim_start().to_owned();
    let options = permissions(options);
    let dialog = Dialog {
        // The change itself stands above, with the output.
        is_whole: is_command,
        ..dialog(Kind::Permission, question, content, options)
    };
    Some((start, dialog))
}

fn is_cut(line: &str) -> bool {
    let line = line.trim();
    line == "↓" || line.starts_with("[… ")
}

/// Everything from the first line of the command on. What is before it says where it runs and why.
fn command(lines: &[&str]) -> Option<Vec<String>> {
    let begin = lines.iter().position(|line| line.starts_with("  $ "))?;
    let (before, command) = lines.split_at(begin);
    let mut content = without_inset(command);
    let first = content.first_mut()?;
    *first = first.strip_prefix("$ ")?.to_owned();
    let place = before
        .iter()
        .find(|line| line.starts_with("  Environment: "))?;
    if *place != "  Environment: local" {
        content.push(place.trim_start().to_owned());
    }
    Some(content)
}

fn question(lines: &[&str]) -> Option<(usize, Dialog)> {
    let start = only(lines, |line| line.starts_with("  Question "))?;
    if lines[start] != ONE_QUESTION {
        return None;
    }
    let inside = trimmed(&lines[start + 1..]);
    let (first, options) = QUESTION.read(inside)?;
    let question = joined(&inside[..first], "  ")?;
    let mut options: Vec<_> = options.into_iter().map(answer).collect::<Option<_>>()?;
    let last = options.last_mut().filter(|last| last.label == NO_ANSWER)?;
    last.is_text = true;
    Some((start, dialog(Kind::Question, question, Vec::new(), options)))
}

/// What describes it stands in a column of its own.
fn answer(found: Found) -> Option<Choice> {
    let (label, note) = found.label.split_once("  ").unwrap_or((found.label, ""));
    let mut parts = vec![note.trim_start()];
    parts.extend(found.below);
    // Without a column what follows would be a part of the label.
    (parts.len() == 1 || !note.is_empty()).then(|| Choice {
        label: label.to_owned(),
        note: parts.join(" "),
        is_text: false,
    })
}
