//! Claude: a rule over the whole width, and everything under it is the dialog. Only the program
//! itself begins a line in the first column there.

use super::options::{Look, answers, permissions};
use super::{Dialog, Kind, dialog, is_rule, joined, trimmed, without_inset};

const PERMISSION: Look = Look {
    inset: " ",
    marker: '❯',
};
const QUESTION: Look = Look {
    inset: "  ",
    marker: '❯',
};
const OLD_QUESTION: Look = Look {
    inset: "",
    marker: '❯',
};
/// Without one of these the end of the dialog is out of sight.
const PERMISSION_ENDS: [&str; 3] = [
    " tab to amend · esc to cancel",
    " enter to confirm · esc to cancel",
    " Esc to cancel · Tab to amend",
];
const QUESTION_END: &str = "  ↑/↓ to navigate · enter to select · esc to cancel";
const OLD_QUESTION_END: &str = "Enter to select · ↑/↓ to navigate · Esc to cancel";

/// The dialog and its first line.
pub fn parse(lines: &[&str]) -> Option<(usize, Dialog)> {
    let (last, above) = lines.split_last()?;
    match *last {
        QUESTION_END => question(above),
        OLD_QUESTION_END => old_question(above),
        last if PERMISSION_ENDS.contains(&last) => permission(above),
        _ => None,
    }
}

fn last_rule(lines: &[&str], sign: char) -> Option<usize> {
    lines.iter().rposition(|line| is_rule(line, sign))
}

fn permission(lines: &[&str]) -> Option<(usize, Dialog)> {
    let start = last_rule(lines, '─')?;
    let inside = trimmed(&lines[start + 1..]);
    let (first, options) = PERMISSION.read(inside)?;
    let above = &inside[..first];
    let end = last_rule(above, '╌')?;
    let begin = last_rule(&above[..end], '╌')?;
    let (head, body, under) = (&above[..begin], &above[begin + 1..end], &above[end + 1..]);
    // Our own words of the dialog stand alone, and a warning can stand over them.
    let asks = under
        .iter()
        .rposition(|line| line.starts_with(" Do you want to "))?;
    let question = joined(&under[asks..], " ").filter(|question| question.ends_with('?'))?;
    let mut content = command(body)?;
    content.extend(without_inset(&under[..asks]));
    // The second line of a command is what the agent calls it, and the command says it better.
    let head = without_inset(head);
    if head.first()? != "Bash command" {
        content.splice(0..0, head);
    }
    let options = permissions(options);
    let dialog = dialog(Kind::Permission, question, content, options);
    Some((start, dialog))
}

/// More than one line, or one that is wrapped, has a bar before it.
fn command(body: &[&str]) -> Option<Vec<String>> {
    let bars = body.iter().map(|line| {
        let line = line.strip_prefix(" │")?;
        line.strip_prefix(' ')
            .or(Some("").filter(|_| line.is_empty()))
    });
    let lines: Vec<String> = match bars.collect::<Option<Vec<_>>>() {
        Some(lines) => lines.into_iter().map(str::to_owned).collect(),
        None => without_inset(body),
    };
    (!lines.is_empty()).then_some(lines)
}

fn question(lines: &[&str]) -> Option<(usize, Dialog)> {
    let start = last_rule(lines, '─')?;
    let inside = trimmed(&lines[start + 1..]);
    let (first, options) = QUESTION.read(inside)?;
    let [head, text @ ..] = &inside[..first] else {
        return None;
    };
    // Several questions have their names here, and a key leads only to the next one.
    head.strip_prefix("  Ask · ")?;
    let question = joined(text, "  │ ").or_else(|| joined(text, "  "))?;
    let options = answers(options, "Type something else")?;
    Some((start, dialog(Kind::Question, question, Vec::new(), options)))
}

fn old_question(lines: &[&str]) -> Option<(usize, Dialog)> {
    let (last, above) = trimmed(lines).split_last()?;
    let (below, above) = above.split_last()?;
    let start = last_rule(above, '─').filter(|_| is_rule(below, '─'))?;
    let (first, options) = OLD_QUESTION.read(&above[start + 1..])?;
    // The number goes on behind the rule.
    let number = last.strip_prefix("  ")?.strip_suffix(". Chat about this")?;
    if number != (options.len() + 1).to_string() {
        return None;
    }
    let [head, text @ ..] = &above[start + 1..][..first] else {
        return None;
    };
    head.strip_prefix(" ☐ ")?;
    let question = joined(text, "")?;
    let options = answers(options, "Type something.")?;
    Some((start, dialog(Kind::Question, question, Vec::new(), options)))
}
