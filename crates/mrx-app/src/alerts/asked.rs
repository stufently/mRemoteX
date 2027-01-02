//! What the dialog of an agent looks like in a notification, and which answers can be given there. The
//! rule is strict: whoever answers has to see all of what they agree to.

use mrx_agent::dialog::{Choice, Dialog, Kind};
use unicode_width::UnicodeWidthStr as _;

use crate::visible::visible;

/// Windows shows five, and one of them opens the agent.
const MOST: usize = 4;
/// The answers to a permission that are about this one time. Whatever else an agent offers, such as to
/// allow it always, stays in the terminal.
const ONCE: [&str; 4] = ["Yes", "Yes, proceed", "Yes, allow once", "No"];
/// Longer ones are cut in a button. Such an answer stays in the terminal.
const OPTION: usize = 30;
/// What surely fits into a notification: characters, lines and the pixels of one.
pub const CHARS: usize = 300;
const LINES: usize = 4;
const WIDTH: usize = 320;

/// The question and what it is about, or the options to choose from.
pub fn text_of(dialog: &Dialog) -> String {
    let mut lines = vec![dialog.question.clone()];
    lines.extend(dialog.content.iter().cloned());
    if dialog.kind == Kind::Question {
        let options = answers(dialog).map(|(digit, option)| match option.note.as_str() {
            "" => format!("{digit}. {}", option.label),
            note => format!("{digit}. {} – {note}", option.label),
        });
        lines.push(options.collect::<Vec<_>>().join("; "));
    }
    lines.retain(|line| !line.trim().is_empty());
    lines.join("\n")
}

/// The digit that gives an answer, and the words of the agent for it. Empty: this question can only be
/// answered in the terminal.
pub fn buttons(dialog: &Dialog) -> Vec<(u8, String)> {
    // `text_of` leaves out empty lines, and those of a command can be a part of what it does.
    let has_gap = dialog.content.iter().any(|line| line.trim().is_empty());
    let is_seen = dialog.is_whole && !has_gap && fits(&text_of(dialog)) && is_plain(dialog);
    let buttons: Vec<_> = match dialog.kind {
        _ if !is_seen => Vec::new(),
        Kind::Permission => {
            let once = answers(dialog).map(|(digit, option)| (digit, permission(&option.label)));
            let once = once.filter(|(_, label)| ONCE.contains(label));
            once.map(|(digit, label)| (digit, label.to_owned()))
                .collect()
        }
        Kind::Question => {
            let all = answers(dialog);
            all.map(|(digit, option)| (digit, format!("{digit}. {}", option.label)))
                .collect()
        }
    };
    let has = |found: fn(&str) -> bool| buttons.iter().any(|(_, label)| found(label));
    let is_good = match dialog.kind {
        // Never only one of the two.
        Kind::Permission => has(|label| label == "No") && has(|label| label.starts_with("Yes")),
        Kind::Question => buttons.iter().all(|(_, label)| label.width() <= OPTION),
    };
    let mut labels: Vec<_> = buttons.iter().map(|(_, label)| label).collect();
    labels.sort();
    labels.dedup();
    let are_different = labels.len() == buttons.len();
    match is_good && are_different && buttons.len() <= MOST {
        true => buttons,
        false => Vec::new(),
    }
}

fn answers(dialog: &Dialog) -> impl Iterator<Item = (u8, &Choice)> {
    let all = (1..).zip(&dialog.options);
    all.filter(|(_, option)| !option.is_text)
}

/// Without the key at its end. What comes after a "No" is only possible in the terminal.
fn permission(label: &str) -> &str {
    if label.starts_with("No, ") {
        return "No";
    }
    let key = label
        .strip_suffix(')')
        .and_then(|label| label.rsplit_once(" ("));
    match key {
        Some((words, "y" | "p" | "a" | "esc")) => words,
        _ => label,
    }
}

fn fits(text: &str) -> bool {
    let lines = text.split('\n').map(rows);
    text.chars().count() <= CHARS && lines.sum::<usize>() <= LINES
}

/// How many lines Windows makes of this one: a word that does not fit begins the next one.
fn rows(line: &str) -> usize {
    let (mut rows, mut used) = (1, 0);
    for (index, word) in line.split(' ').enumerate() {
        let space = if index == 0 { 0 } else { pixels(' ') };
        let word = word.chars().map(pixels).sum::<usize>();
        if used > 0 && used + space + word > WIDTH {
            rows += 1;
            used = word;
        } else {
            used += space + word;
        }
        while used > WIDTH {
            rows += 1;
            used -= WIDTH;
        }
    }
    rows
}

/// At most so wide is a letter in the font of Windows.
fn pixels(c: char) -> usize {
    match c {
        ' ' | 'i' | 'j' | 'l' | 'I' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' => 4,
        't' | 'f' | 'r' | '(' | ')' | '[' | ']' | '/' | '-' => 6,
        'm' | 'M' | 'W' | '@' | '%' => 14,
        'w' | 'A'..='Z' | '+' | '<' | '=' | '>' | '~' | '&' => 11,
        ' '..='~' => 8,
        _ => 16,
    }
}

/// Nothing there is hidden, cut or shown in another order.
fn is_plain(dialog: &Dialog) -> bool {
    let options = dialog.options.iter();
    let options = options.flat_map(|option| [&option.label, &option.note]);
    let mut texts = dialog
        .content
        .iter()
        .chain([&dialog.question])
        .chain(options);
    // Claude writes "<U+200B>" in the place of a sign that nobody sees.
    let is_whole = !texts.any(|text| text.contains('…') || text.contains("<U+"));
    is_whole && dialog.region.text.chars().all(|c| c == '\n' || is_clear(c))
}

/// It is what it looks like.
fn is_clear(c: char) -> bool {
    let is_other = matches!(c,
        // Looks like a space, or like nothing.
        '\u{a0}' | '\u{34f}' | '\u{115f}' | '\u{1160}' | '\u{1680}' | '\u{17b4}' | '\u{17b5}'
        | '\u{180b}'..='\u{180f}' | '\u{2000}'..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{2800}'
        | '\u{3000}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffd}'
        | '\u{e0100}'..='\u{e01ef}'
        // Of a font that Windows does not have.
        | '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..='\u{10ffff}'
        // From right to left.
        | '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefe}'
        | '\u{10800}'..='\u{10fff}' | '\u{1e800}'..='\u{1efff}');
    !is_other && visible(c) == c
}

#[cfg(test)]
mod tests {
    use mrx_agent::dialog::parse;
    use mrx_core::Agent;

    use super::*;

    const YES_NO: &[(u8, &str)] = &[(1, "Yes"), (4, "No")];

    fn of(name: &str, from: &str, to: &str) -> Vec<(u8, String)> {
        let path = format!("../mrx-agent/tests/screen/samples/{name}.txt");
        let screen = std::fs::read_to_string(path).unwrap();
        let changed = screen.replace(from, to);
        assert!(from.is_empty() || changed != screen, "{name}: {from}");
        let agent = match name.split('-').next().unwrap() {
            "claude" => Agent::Claude,
            "codex" => Agent::Codex,
            _ => Agent::Qwen,
        };
        buttons(&parse(agent, &changed).expect(name))
    }

    #[test]
    fn whoever_answers_sees_all_of_the_question() {
        let (claude, codex) = ("claude-2.1.358-bash-130", "codex-0.180.0-bash-130");
        let long = format!("touch /tmp/{}", "x".repeat(75));
        let (codex_yes_no, qwen) = (
            [(1, "Yes, proceed"), (3, "No")],
            [(1, "Yes, allow once"), (4, "No")],
        );
        let a_or_b = [(1, "1. A"), (2, "2. B")];
        for (name, from, to, expected) in [
            (claude, "", "", YES_NO),
            ("claude-2.1.335-bash-70", "", "", YES_NO),
            ("claude-2.1.358-fetch-130", "", "", &[]),
            (codex, "", "", &codex_yes_no),
            ("codex-0.165.0-bash-130", "", "", &codex_yes_no),
            ("qwen-0.36.0-bash-130", "", "", &qwen),
            ("claude-2.1.358-ask-130", "", "", &a_or_b),
            ("codex-0.180.0-ask-130", "", "", &a_or_b),
            ("qwen-0.36.0-ask-130", "", "", &a_or_b),
            // Too long, or more lines than a notification has.
            ("claude-2.1.358-long-130", "", "", &[]),
            ("claude-2.1.358-lines-130", "", "", &[]),
            ("claude-2.1.358-write-130", "", "", &[]),
            ("claude-2.1.358-four-70", "", "", &[]),
            (
                codex,
                "$ touch /tmp/made",
                &format!("$ {long}"),
                &codex_yes_no,
            ),
            (codex, "$ touch /tmp/made", &format!("$ {long}y"), &[]),
            // An empty line in the command.
            (claude, "touch /tmp/made", "echo 'a\n\n   b'", &[]),
            // As many letters, but wide ones.
            (
                codex,
                "$ touch /tmp/made",
                &format!("$ {}", long.replace('x', "W")),
                &[],
            ),
            // To allow it always is for the terminal.
            (
                "qwen-0.36.0-write-130",
                "",
                "",
                &[(1, "Yes, allow once"), (3, "No")],
            ),
            // Not all of it is in the dialog.
            ("codex-0.180.0-write-130", "", "", &[]),
            (codex, "$ touch /tmp/made", "$ touch … made", &[]),
            // Hidden, or in another order.
            ("claude-2.1.358-hid-130", "", "", &[]),
            ("qwen-0.36.0-hid-130", "", "", &[]),
            (codex, "$ touch /tmp/made", "$ touch /tmp/\u{5d0}", &[]),
            (codex, "$ touch /tmp/made", "$ touch\u{a0}/tmp/made", &[]),
            (codex, "$ touch /tmp/made", "$ touch /tmp/\u{3164}", &[]),
            (codex, "$ touch /tmp/made", "$ touch /tmp/\u{fffd}", &[]),
            (codex, "$ touch /tmp/made", "$ touch /tmp/ж", &codex_yes_no),
        ] {
            let found = of(name, from, to);
            let found: Vec<_> = found
                .iter()
                .map(|(digit, label)| (*digit, label.as_str()))
                .collect();
            assert_eq!(found, expected, "{name}: {to}");
        }
    }
}
