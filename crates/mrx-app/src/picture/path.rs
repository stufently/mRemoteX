//! How a path is written, so that an agent reads it as one: Codex takes the pasted text apart like a
//! shell and attaches only one word, and Claude Code takes off the quotes of a terminal.

use mrx_tmux::quote;

/// For a program on Linux.
pub fn posix(path: &str) -> String {
    let is_plain = |c: char| c.is_alphanumeric() || "/._-+@%:,=".contains(c);
    match path.chars().all(is_plain) {
        true => path.to_owned(),
        false => quote::sh(path),
    }
}

/// For a program on Windows, as Explorer writes it. No name there has a quote.
pub fn windows(path: &str) -> String {
    let is_plain = |c: char| c.is_alphanumeric() || r"\/._-:~".contains(c);
    match path.chars().all(is_plain) {
        true => path.to_owned(),
        false => format!("\"{path}\""),
    }
}

/// Where WSL has the disks of Windows unless somebody has changed that. None: a path in the network.
pub fn wsl(path: &str) -> Option<String> {
    let (disk, rest) = path.split_once(r":\")?;
    let mut letters = disk.chars();
    let (Some(letter), None) = (letters.next(), letters.next()) else {
        return None;
    };
    let letter = letter.is_ascii_alphabetic().then_some(letter)?;
    let rest = rest.replace('\\', "/");
    Some(format!("/mnt/{}/{rest}", letter.to_ascii_lowercase()))
}
