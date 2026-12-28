//! Text of a person inside of a script.

/// One word for `/bin/sh`, whatever is in it. A script cannot have a NUL.
pub(crate) fn sh(text: &str) -> String {
    let text = text.replace('\0', "").replace('\'', r"'\''");
    format!("'{text}'")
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
