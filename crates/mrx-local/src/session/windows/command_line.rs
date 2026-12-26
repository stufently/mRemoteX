//! Texts for `CreateProcessW`.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::OsStrExt as _;
use std::path::Path;

/// The longest command line of Windows, with the NUL.
const MAX_COMMAND_LINE: usize = 32767;

const QUOTE: u16 = b'"' as u16;
const BACKSLASH: u16 = b'\\' as u16;

/// The program and its arguments, so that `CommandLineToArgvW` gives them back.
pub(super) fn command_line(program: &Path, args: &[String]) -> io::Result<Vec<u16>> {
    // The first word has other rules: a backslash is never special, and a path has no
    // quotes.
    let mut line = vec![QUOTE];
    line.extend(program.as_os_str().encode_wide());
    line.push(QUOTE);
    for arg in args {
        line.push(b' '.into());
        push_arg(&mut line, arg);
    }
    if line.contains(&0) || line.len() >= MAX_COMMAND_LINE {
        return Err(io::Error::other("the command line is not valid"));
    }
    line.push(0);
    Ok(line)
}

/// Backslashes count only before a quote: there each of them is doubled, and one more
/// makes the quote a part of the text.
fn push_arg(line: &mut Vec<u16>, arg: &str) {
    let quoted = arg.is_empty() || arg.contains([' ', '\t', '\n', '\x0b']);
    if quoted {
        line.push(QUOTE);
    }
    let mut backslashes = 0;
    for unit in arg.encode_utf16() {
        match unit {
            BACKSLASH => backslashes += 1,
            QUOTE => {
                line.extend(std::iter::repeat_n(BACKSLASH, backslashes + 1));
                backslashes = 0;
            }
            _ => backslashes = 0,
        }
        line.push(unit);
    }
    if quoted {
        line.extend(std::iter::repeat_n(BACKSLASH, backslashes));
        line.push(QUOTE);
    }
}

/// The variables of this program and one more: "NAME=value" with NUL after each and at the
/// end. Windows wants them sorted, and names in other letters are the same name.
pub(super) fn environment(
    variables: impl Iterator<Item = (OsString, OsString)>,
    (name, value): (&str, &str),
) -> Vec<u16> {
    let mut sorted = BTreeMap::new();
    for (name, value) in variables.chain([(name.into(), value.into())]) {
        let key: Vec<u16> = name.to_ascii_uppercase().encode_wide().collect();
        sorted.insert(key, entry(&name, &value));
    }
    let mut block: Vec<u16> = sorted.into_values().flatten().collect();
    block.push(0);
    block
}

fn entry(name: &OsStr, value: &OsStr) -> Vec<u16> {
    let name = name.encode_wide().chain([b'='.into()]);
    name.chain(value.encode_wide()).chain([0]).collect()
}

#[cfg(test)]
mod tests;
