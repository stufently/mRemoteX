//! Ends a session.

use crate::mark::line;
use crate::trouble::{Trouble, trouble};
use crate::{Mark, Script, SessionKey};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EndProblem {
    /// It had ended before.
    Gone,
    /// tmux refused, or nobody knows what happened: a poll tells.
    Failed,
}

/// Ends this very session and never another one that has its number now.
pub fn script(key: &SessionKey, mark: &Mark) -> Script {
    let n = mark.as_str();
    let (target, condition) = (key.target(), key.condition());
    let (errors_begin, errors_end) = (mark.errors_begin("R"), mark.errors_end());
    Script::new(
        mark,
        &format!(
            "{errors_begin}\n\
             tmux -u if-shell -F -t '{target}' '{condition}' \
             'kill-session -t {target}' 'display-message -p {n}GONE' </dev/null\n\
             echo \"{n}R$?\"\n\
             {errors_end}"
        ),
    )
}

pub fn read(mark: &Mark, stdout: &[u8], stderr: &[u8]) -> Result<(), EndProblem> {
    let text = String::from_utf8_lossy(stdout);
    let mut status = None;
    for part in mark.parts(&text).ok_or(EndProblem::Failed)? {
        if part == "GONE\n" {
            return Err(EndProblem::Gone);
        }
        status = status.or(line(part, "R"));
    }
    let errors = String::from_utf8_lossy(stderr);
    match (status, mark.errors(&errors, "R").and_then(trouble)) {
        (Some("0"), _) => Ok(()),
        (Some(_), Some(Trouble::Nothing)) => Err(EndProblem::Gone),
        _ => Err(EndProblem::Failed),
    }
}

/// Rename only the exact session that the user selected. A restricted literal
/// alphabet keeps the nested tmux command free of formats and delimiters.
pub fn rename(key: &SessionKey, name: &str, mark: &Mark) -> Option<Script> {
    crate::create::check_name(name).ok()?;
    if !name
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-'))
    {
        return None;
    }
    let n = mark.as_str();
    let (target, condition) = (key.target(), key.condition());
    Some(Script::new(
        mark,
        &format!(
            "tmux -u if-shell -F -t '{target}' '{condition}' 'rename-session -t {target} -- {name}' 'display-message -p {n}GONE' </dev/null\necho \"{n}R$?\""
        ),
    ))
}
