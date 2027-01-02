//! What an agent has said last, read from the text of its screen after the end of a turn. The same
//! rule as for `dialog`: what does not look as in the samples is None, and so is an answer of which
//! nobody can tell where it begins.

use mrx_core::Agent;

/// The last answer, or its last lines after an "…" if the start is out of sight. None also if the turn
/// has ended without words. `screen`: as for `dialog::parse`.
pub fn said(agent: Agent, screen: &str) -> Option<String> {
    let lines: Vec<_> = screen.lines().collect();
    let (look, block) = match agent {
        Agent::Claude => (&CLAUDE, above_claudes_input(&lines)?),
        Agent::Codex => (&CODEX, above_codexes_input(&lines)?),
        Agent::Qwen | Agent::OpenCode | Agent::Antigravity => return None,
    };
    let start = block.iter().rposition(|line| is_first(line));
    let (is_cut, text) = match start {
        Some(start) if block[start].starts_with(look.says) => (false, &block[start..]),
        // Codex keeps the question on the first line while the answer goes by under it.
        Some(0) if look.keeps_question && block.len() > FEW => (true, &block[1..]),
        None if block.len() > FEW => (true, block),
        _ => return None,
    };
    let parts = paragraphs(text);
    let is_tool = text.iter().any(|line| line.starts_with(look.result));
    if is_tool || parts.last().is_none_or(|last| is_action(last)) {
        return None;
    }
    Some(match is_cut {
        // Of a long paragraph the end: it says how it has turned out.
        true => {
            let last = text.iter().rposition(|line| line.trim().is_empty());
            let last = &text[last.map_or(0, |gap| gap + 1)..];
            let last = last[last.len().saturating_sub(LAST)..].iter();
            format!(
                "… {}",
                last.map(|line| line.trim()).collect::<Vec<_>>().join(" ")
            )
        }
        false => parts.join("\n"),
    })
}

struct Look {
    /// Before an answer, and before the call of a tool.
    says: &'static str,
    /// Before what a tool has given.
    result: &'static str,
    keeps_question: bool,
}

const CLAUDE: Look = Look {
    says: "● ",
    result: "  ⎿",
    keeps_question: false,
};
const CODEX: Look = Look {
    says: "• ",
    result: "  └ ",
    keeps_question: true,
};
/// So many lines without a start can also be a question of several lines.
const FEW: usize = 8;
/// So many lines of an answer without a start.
const LAST: usize = 3;
/// Codex has no more under its input. A dialog has.
const STATUS: usize = 3;

/// Claude ends its turn with a line of how long it took. Without it there is something else.
fn above_claudes_input<'a, 'b>(lines: &'b [&'a str]) -> Option<&'b [&'a str]> {
    let is_rule = |line: &&str| line.starts_with("──────────");
    let under = lines.iter().rposition(is_rule)?;
    let over = lines[..under].iter().rposition(is_rule)?;
    if !lines[over + 1].starts_with('❯') {
        return None;
    }
    let mut above = without_gap(&lines[..over]);
    // A hint at the right edge.
    if let [rest @ .., last] = above
        && last.starts_with("          ")
    {
        above = without_gap(rest);
    }
    let (end, above) = above.split_last()?;
    (end.starts_with("✻ ") && end.contains(" for ")).then(|| without_gap(above))
}

fn above_codexes_input<'a, 'b>(lines: &'b [&'a str]) -> Option<&'b [&'a str]> {
    let input = lines.iter().rposition(|line| line.starts_with('›'))?;
    // A dialog has the same sign before the option that is chosen.
    let typed = lines[input].trim_start_matches(['›', ' ']);
    let word = typed.split(' ').next()?.strip_suffix('.');
    if word.is_some_and(|number| number.parse::<u32>().is_ok()) {
        return None;
    }
    let under = lines[input + 1..].iter();
    if under.filter(|line| !line.trim().is_empty()).count() > STATUS {
        return None;
    }
    let mut above = without_gap(&lines[..input]);
    if let [rest @ .., last] = above
        && last.starts_with("──────────")
    {
        above = without_gap(rest);
    }
    if let [rest @ .., last] = above
        && last.starts_with("  Worked for ")
    {
        above = without_gap(rest);
    }
    let gap = above.iter().rposition(|line| !line.starts_with("    "))?;
    if above[gap].starts_with("  └ Tip: ") {
        above = without_gap(&above[..gap]);
    }
    Some(above)
}

fn without_gap<'a, 'b>(mut lines: &'b [&'a str]) -> &'b [&'a str] {
    while let [rest @ .., last] = lines
        && last.trim().is_empty()
    {
        lines = rest;
    }
    lines
}

/// Only the program itself writes into the first column.
fn is_first(line: &str) -> bool {
    !line.is_empty() && !line.starts_with(' ')
}

/// Without the line breaks of the screen. Each point of a list is a part of its own.
fn paragraphs(lines: &[&str]) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut is_new = true;
    for (index, line) in lines.iter().enumerate() {
        let line = match index {
            // The sign before the answer.
            0 => line.split_once(' ').map_or("", |(_, line)| line),
            _ => line,
        };
        let line = line.trim();
        let is_point = ["- ", "• ", "* "].iter().any(|sign| line.starts_with(sign));
        match parts.last_mut() {
            _ if line.is_empty() => {}
            Some(part) if !is_new && !is_point => {
                part.push(' ');
                part.push_str(line);
            }
            _ => parts.push(line.to_owned()),
        }
        is_new = line.is_empty();
    }
    parts
}

/// Claude sums up its tools in a line that looks like a part of the answer, and names one with what it
/// is for, as in "Bash(ls)".
fn is_action(part: &str) -> bool {
    const SUMS: [&str; 8] = [
        "Ran ",
        "Read ",
        "Edited ",
        "Wrote ",
        "Searched ",
        "Listed ",
        "Fetched ",
        "Did not run ",
    ];
    const OF: [&str; 8] = [
        "command", "file", "pattern", "director", "call", "page", "agent", "tool",
    ];
    let has_sum = SUMS.iter().any(|sum| {
        let mut rest = part.strip_prefix(sum).unwrap_or_default().split(' ');
        let count = rest.next().unwrap_or_default();
        let is_count = !count.is_empty() && count.bytes().all(|byte| byte.is_ascii_digit());
        is_count && rest.any(|word| OF.iter().any(|of| word.starts_with(of)))
    });
    let call = part.split_once('(').map_or("", |(name, _)| name);
    let is_call = call.starts_with(|c: char| c.is_ascii_uppercase())
        && call.chars().all(|c| c.is_ascii_alphanumeric())
        && part.ends_with(')');
    has_sum || is_call
}
