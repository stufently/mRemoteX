//! `*` and `?`: in the names of hosts, and in the paths of included files.

use std::fs;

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

/// The paths that fit, in the order of `ssh`. The path has `/` between its parts. `left` is
/// how many entries of folders may still be looked at.
pub(super) fn paths(path: &str, left: &mut usize) -> Result<Vec<String>, TooMany> {
    let mut found = vec![String::new()];
    for (number, part) in path.split('/').enumerate() {
        if number > 0 {
            found.iter_mut().for_each(|path| path.push('/'));
        }
        if !has_wildcard(part) {
            found.iter_mut().for_each(|path| path.push_str(part));
            continue;
        }
        let mut next = Vec::new();
        for folder in &found {
            for name in names(folder, left)? {
                let is_hidden = name.starts_with('.') && !part.starts_with('.');
                if !is_hidden && matches(&name, part, &mut 0) {
                    next.push(format!("{folder}{name}"));
                }
            }
        }
        found = next;
    }
    found.sort_unstable();
    Ok(found)
}

/// None are in a folder that cannot be read.
fn names(folder: &str, left: &mut usize) -> Result<Vec<String>, TooMany> {
    *left = left.checked_sub(1).ok_or(TooMany)?;
    let mut names = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten() {
        *left = left.checked_sub(1).ok_or(TooMany)?;
        names.extend(entry.ok().and_then(|it| it.file_name().into_string().ok()));
    }
    Ok(names)
}
