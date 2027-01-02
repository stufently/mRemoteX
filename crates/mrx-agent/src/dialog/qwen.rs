//! Qwen: the line of the tool begins the dialog, with a "?" where nothing else of it stands.

use super::options::{Look, answers, permissions};
use super::{Dialog, Kind, dialog, joined, trimmed, without_inset};

const PERMISSION: Look = Look {
    inset: "   ",
    marker: '›',
};
const QUESTION: Look = Look {
    inset: "   ",
    marker: '❯',
};
const QUESTION_END: &str = "   ↑/↓: Navigate | Enter: Select | Esc: Cancel";
const SHELL: &str = "  ? Shell ";
/// The bar and its handle.
const BAR: [char; 2] = ['│', '█'];

/// The dialog and its first line.
pub fn parse(lines: &[&str]) -> Option<(usize, Dialog)> {
    let lines = &without_bar(lines)[..];
    let start = lines.iter().rposition(|line| line.starts_with("  ? "))?;
    // The head can be wrapped, and it ends with an empty line.
    let length = lines[start..].iter().position(|line| line.is_empty())?;
    let (head, inside) = lines[start..].split_at(length);
    let inside = trimmed(inside);
    let dialog = match inside.split_last()? {
        (&QUESTION_END, above) => question(trimmed(above)),
        _ => permission(head, inside),
    };
    Some((start, dialog?))
}

/// The older versions draw a bar at the right edge, over the whole height, as soon as there is something
/// to scroll. In a single line such a sign belongs to the command.
fn without_bar<'a>(lines: &[&'a str]) -> Vec<&'a str> {
    let width = |line: &str| line.chars().count();
    let last = lines.iter().rfind(|line| line.ends_with(BAR));
    let edge = last.map(|line| width(line)).filter(|edge| {
        let at_edge = |line: &&&str| line.ends_with(BAR) && width(line) == *edge;
        lines.iter().filter(at_edge).count() * 2 > lines.len()
    });
    let lines = lines.iter().map(|line| match line.strip_suffix(BAR) {
        Some(text) if Some(width(line)) == edge => text.trim_end_matches(' '),
        _ => line,
    });
    lines.collect()
}

fn permission(head: &[&str], inside: &[&str]) -> Option<Dialog> {
    let (first, options) = PERMISSION.read(inside)?;
    let above = trimmed(&inside[..first]);
    let gap = above.iter().rposition(|line| line.is_empty())?;
    let question = joined(&above[gap..], "   ").filter(|question| question.ends_with('?'))?;
    let body = &above[..gap];
    if body.iter().any(|line| is_cut(line)) {
        return None;
    }
    let mut content = without_inset(body);
    if content.is_empty() {
        return None;
    }
    if !head[0].starts_with(SHELL) {
        let head = head.iter().map(|line| line.trim_start_matches(' '));
        let head = head.collect::<Vec<_>>().join(" ");
        let head = head
            .trim_start_matches("? ")
            .trim_end_matches('←')
            .trim_end();
        content.insert(0, head.to_owned());
    }
    let options = permissions(options);
    Some(dialog(Kind::Permission, question, content, options))
}

fn is_cut(line: &str) -> bool {
    let line = line.trim_start_matches(' ');
    line.starts_with("... ") && line.ends_with(" hidden ...")
}

fn question(inside: &[&str]) -> Option<Dialog> {
    let (first, options) = QUESTION.read(inside)?;
    // With several questions their names stand in one line, and the last line says more.
    let [_, text @ ..] = &inside[..first] else {
        return None;
    };
    let question = joined(text, "   ")?;
    let options = answers(options, "Type something...")?;
    Some(dialog(Kind::Question, question, Vec::new(), options))
}
