//! `*` and `?`: in the names of hosts, and in the paths of included files.

use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;

/// One sign is one byte, as for `ssh`. `steps` counts the work.
pub(super) fn matches(text: &str, pattern: &str, steps: &mut usize) -> bool {
    let (text, pattern) = (text.as_bytes(), pattern.as_bytes());
    let (mut at, mut place) = (0, 0);
    // Behind the last star, and where the text goes on if the star takes one sign more.
    let mut star: Option<(usize, usize)> = None;
    loop {
        *steps += 1;
        match pattern.get(place) {
            Some(b'*') => {
                place += 1;
                star = Some((place, at));
                continue;
            }
            Some(&sign) if at < text.len() && (sign == b'?' || sign == text[at]) => {
                place += 1;
                at += 1;
                continue;
            }
            None if at == text.len() => return true,
            _ => {}
        }
        let Some((after, from)) = star else {
            return false;
        };
        if from == text.len() {
            return false;
        }
        star = Some((after, from + 1));
        (place, at) = (after, from + 1);
    }
}

pub(super) fn has_wildcard(text: &str) -> bool {
    text.contains(['*', '?'])
}

/// More was looked at than there may be.
pub(super) struct TooMany;

/// What stands between two `/` of a path.
pub(super) struct Part {
    pub(super) text: String,
    pub(super) is_pattern: bool,
}

pub(super) struct Found {
    /// In the order of `ssh`.
    pub(super) paths: Vec<String>,
    /// False: a folder could not be read, so some can be missing.
    pub(super) is_complete: bool,
}

/// The paths that fit. `left` is how many entries of folders may still be looked at.
pub(super) fn paths(parts: &[Part], left: &mut usize) -> Result<Found, TooMany> {
    let mut found = vec![String::new()];
    let mut is_complete = true;
    for (number, part) in parts.iter().enumerate() {
        if number > 0 {
            found.iter_mut().for_each(|path| path.push('/'));
        }
        let text = &part.text;
        if !part.is_pattern {
            found.iter_mut().for_each(|path| path.push_str(text));
            continue;
        }
        let mut next = Vec::new();
        for folder in &found {
            let mut names = Vec::new();
            is_complete &= read(folder, &mut names, left)?;
            for name in names {
                // One that is no text cannot be opened by its path here.
                let shown = name.to_string_lossy();
                let is_hidden = shown.starts_with('.') && !text.starts_with('.');
                if is_hidden || !matches(&shown, text, &mut 0) {
                    continue;
                }
                match name.to_str() {
                    Some(name) => next.push(format!("{folder}{name}")),
                    None => is_complete = false,
                }
            }
        }
        found = next;
    }
    found.sort_unstable();
    Ok(Found {
        paths: found,
        is_complete,
    })
}

/// False: not all names could be read. A folder that is not there has none.
fn read(folder: &str, names: &mut Vec<OsString>, left: &mut usize) -> Result<bool, TooMany> {
    *left = left.checked_sub(1).ok_or(TooMany)?;
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) => return Ok(is_missing(error.kind())),
    };
    let mut is_complete = true;
    for entry in entries {
        *left = left.checked_sub(1).ok_or(TooMany)?;
        match entry {
            Ok(entry) => names.push(entry.file_name()),
            Err(_) => is_complete = false,
        }
    }
    Ok(is_complete)
}

pub(super) fn is_missing(kind: ErrorKind) -> bool {
    matches!(kind, ErrorKind::NotFound | ErrorKind::NotADirectory)
}
