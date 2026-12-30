//! The answer in pieces.

use super::SetupProblem;

/// The programs that the script asks for.
const TOOLS: [&str; 20] = [
    "awk", "cat", "cmp", "cp", "date", "grep", "head", "ls", "mkdir", "mv", "readlink", "rm",
    "rmdir", "sed", "tr", "wc", "id", "setsid", "sleep", "chmod",
];

/// The parts between the marks. Nothing is copied.
pub(super) fn split<'a>(text: &'a [u8], mark: &[u8]) -> Vec<&'a [u8]> {
    let mut parts = Vec::new();
    let (mut start, mut at) = (0, 0);
    while let Some(found) = text[at..].iter().position(|byte| *byte == mark[0]) {
        at += found;
        if text[at..].starts_with(mark) {
            parts.push(&text[start..at]);
            at += mark.len();
            start = at;
        } else {
            at += 1;
        }
    }
    parts.push(&text[start..]);
    parts
}

pub(super) fn problem(value: &[u8]) -> SetupProblem {
    let value = String::from_utf8_lossy(value);
    match value.lines().next().unwrap_or_default() {
        "system" => SetupProblem::NotLinux,
        "home" => SetupProblem::NoHome,
        "printf" => SetupProblem::OldShell,
        tool => {
            let known = TOOLS.into_iter().find(|known| *known == tool);
            known.map_or(SetupProblem::NoAnswer, SetupProblem::NoTool)
        }
    }
}
