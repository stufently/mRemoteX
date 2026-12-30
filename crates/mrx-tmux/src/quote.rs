//! Text of a person inside of a script.

/// One word for `/bin/sh`, whatever is in it but a NUL: whoever calls this refuses that.
pub fn sh(text: &str) -> String {
    // In one piece: a text that grows leaves copies in the memory.
    let quotes = text.matches('\'').count();
    let mut word = String::with_capacity(text.len() + 3 * quotes + 2);
    word.push('\'');
    for (index, part) in text.split('\'').enumerate() {
        if index > 0 {
            word.push_str(r"'\''");
        }
        word.push_str(part);
    }
    word.push('\'');
    word
}

/// tmux runs `#(command)` also in the name of a new session. Two "#" are one letter, but newer
/// versions leave them alone before a "[". Something empty between them helps: a condition with
/// nothing on both sides.
pub(crate) fn no_format(text: &str) -> String {
    text.replace('#', "##").replace("#[", "##{?1,,}[")
}

/// A semicolon at the end of an argument would end the command of tmux.
pub(crate) fn argument(text: &str) -> String {
    match text.strip_suffix(';') {
        Some(rest) => format!(r"{rest}\;"),
        None => text.to_owned(),
    }
}
