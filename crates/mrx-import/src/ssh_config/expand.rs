//! `~`, `%h` and `${HOME}` in the values of the file.

use std::borrow::Cow;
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

/// A part of the result.
pub(super) struct Piece<'a> {
    pub(super) text: Cow<'a, str>,
    /// It stands so in the file, and not for something else.
    pub(super) is_written: bool,
}

pub(super) fn expand(text: &str, tokens: Tokens, machine: Option<&Machine>) -> Option<String> {
    let pieces = pieces(text, tokens, machine)?;
    Some(pieces.into_iter().map(|piece| piece.text).collect())
}

/// None: something in it cannot be replaced, or it gets too long.
/// Without a machine `${NAME}` is a text like any other.
pub(super) fn pieces<'a>(
    text: &'a str,
    tokens: Tokens<'a>,
    machine: Option<&'a Machine>,
) -> Option<Vec<Piece<'a>>> {
    let mut pieces = Vec::new();
    let mut size = 0;
    let mut add = |text: Cow<'a, str>, is_written| {
        size += text.len();
        pieces.push(Piece { text, is_written });
        (size <= MAX_IMPORT_VALUE_BYTES).then_some(())
    };
    let mut rest = text;
    while let Some(place) = rest.find(['%', '$']) {
        add(rest[..place].into(), true)?;
        rest = &rest[place..];
        if let Some(after) = rest.strip_prefix('%') {
            let sign = after.chars().next()?;
            match tokens.iter().find(|(token, _)| *token == sign) {
                Some((_, value)) => add(local(value), false)?,
                None if sign == '%' => add("%".into(), true)?,
                None => return None,
            }
            rest = &after[sign.len_utf8()..];
        } else if let (Some(after), Some(machine)) = (rest.strip_prefix("${"), machine) {
            let (name, after) = after.split_once('}')?;
            add(local(variable(name, machine)?), false)?;
            rest = after;
        } else {
            add("$".into(), true)?;
            rest = &rest[1..];
        }
    }
    add(rest.into(), true)?;
    Some(pieces)
}

/// Without the `\\?\` of Windows: after it no `/` would stand between folders, and a disk of
/// this computer would look like the network.
pub(super) fn local(path: &str) -> Cow<'_, str> {
    let Some(rest) = path.strip_prefix(r"\\?\") else {
        return path.into();
    };
    let bytes = rest.as_bytes();
    if bytes.first().is_some_and(u8::is_ascii_alphabetic) && bytes.get(1) == Some(&b':') {
        return rest.into();
    }
    match rest.split_at_checked(4) {
        Some((unc, share)) if unc.eq_ignore_ascii_case(r"UNC\") => format!(r"\\{share}").into(),
        _ => path.into(),
    }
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

#[cfg(test)]
mod tests {
    #[test]
    fn path_of_a_disk_is_local() {
        for (path, expected) in [
            (r"\\?\C:\Users\x", r"C:\Users\x"),
            (r"\\?\unc\server\share", r"\\server\share"),
            (r"\\?\Volume{1}\x", r"\\?\Volume{1}\x"),
            (r"\\server\share", r"\\server\share"),
            (r"C:\x", r"C:\x"),
            ("\\\\?\\äöü", "\\\\?\\äöü"),
        ] {
            assert_eq!(super::local(path), expected);
        }
    }
}
