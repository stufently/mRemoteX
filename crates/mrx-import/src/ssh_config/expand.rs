//! `~`, `%h` and `${HOME}` in the values of the file.

use std::path::PathBuf;

use mrx_core::MAX_IMPORT_VALUE_BYTES;

use super::Machine;

/// The result is written to a file that anybody can read, so no other variable gets there.
const VARIABLES: [&str; 8] = [
    "HOME",
    "USERPROFILE",
    "HOMEDRIVE",
    "HOMEPATH",
    "USERNAME",
    "USER",
    "APPDATA",
    "LOCALAPPDATA",
];

/// What stands for a sign after `%`, apart from `%%`.
pub(super) type Tokens<'a> = &'a [(char, &'a str)];

/// None: something in it cannot be replaced, or it gets too long.
/// Without a machine `${NAME}` is a text like any other.
pub(super) fn expand(text: &str, tokens: Tokens, machine: Option<&Machine>) -> Option<String> {
    let mut result = String::new();
    let mut rest = text;
    while let Some(place) = rest.find(['%', '$']) {
        result.push_str(&rest[..place]);
        rest = &rest[place..];
        if let Some(after) = rest.strip_prefix('%') {
            let sign = after.chars().next()?;
            match tokens.iter().find(|(token, _)| *token == sign) {
                Some((_, value)) => result.push_str(value),
                None if sign == '%' => result.push('%'),
                None => return None,
            }
            rest = &after[sign.len_utf8()..];
        } else if let (Some(after), Some(machine)) = (rest.strip_prefix("${"), machine) {
            let (name, after) = after.split_once('}')?;
            result.push_str(variable(name, machine)?);
            rest = after;
        } else {
            result.push('$');
            rest = &rest[1..];
        }
        if result.len() > MAX_IMPORT_VALUE_BYTES {
            return None;
        }
    }
    result.push_str(rest);
    (result.len() <= MAX_IMPORT_VALUE_BYTES).then_some(result)
}

/// A path, where `~` is the home folder. The one of somebody else is not known.
pub(super) fn expand_path(text: &str, tokens: Tokens, machine: &Machine) -> Option<PathBuf> {
    let is_slash = |c: char| c == '/' || c == '\\';
    Some(match text.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with(is_slash) => {
            let rest = expand(rest, tokens, Some(machine))?;
            machine.home.join(rest.trim_start_matches(is_slash))
        }
        Some(_) => return None,
        None => expand(text, tokens, Some(machine))?.into(),
    })
}

fn variable<'a>(name: &str, machine: &'a Machine) -> Option<&'a str> {
    // Windows does not tell `${UserProfile}` from `${USERPROFILE}`.
    let is_same = |other: &str| {
        if cfg!(windows) {
            other.eq_ignore_ascii_case(name)
        } else {
            other == name
        }
    };
    if !VARIABLES.into_iter().any(is_same) {
        return None;
    }
    let mut all = machine.env.iter();
    let (_, value) = all.find(|(other, _)| is_same(other))?;
    Some(value)
}
