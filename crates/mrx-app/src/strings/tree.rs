//! The tree of folders and servers, and the questions about it.

use mrx_core::CommandError;

pub const MENU: &str = "Menu";
pub const ADD_SERVER: &str = "+ Server";
pub const ADD_FOLDER: &str = "+ Folder";
pub const SEARCH: &str = "Search";
pub const NOTHING_FOUND: &str = "Nothing found.";
pub const NO_SERVERS: &str = "No servers yet. “+ Server” adds one.";
pub const NEW_FOLDER: &str = "New folder";
pub const NEW_SERVER: &str = "New server";
pub const NEW_SERVER_NAME: &str = "Name (empty: the host)";
pub const ADD: &str = "Add";
pub const OPEN: &str = "Open";
pub const RENAME: &str = "Rename";
pub const DUPLICATE: &str = "Duplicate";
pub const DELETE: &str = "Delete";
pub const COPY_PASSWORD: &str = "Copy password…";
pub const COPY: &str = "Copy";
pub const PASSWORD_NOT_COPIED: &str = "The password was not copied. Another program may be \
    using the clipboard.";
pub const NOT_CLEARED: &str = "The clipboard could not be cleared";
/// For a program that has closed already.
pub const NOT_CLEARED_AT_THE_END: &str = "The clipboard could not be cleared, because another \
    program is using it. It still has the password that you copied. Copy something else.";

pub const NO_NAME: &str = "Enter a name.";
pub const BAD_HOST: &str = "Enter the name or the address of a host, without a user and a port.";
pub const BAD_PORT: &str = "The port must be a number from 1 to 65535.";

pub const LOGIN_CHANGES: &str = "Use saved passwords or keys for another login?";
pub const LOGIN_CHANGES_TEXT: &str = "After this change these servers get a saved password or a \
    key without a question, at another address or port, for another user, or a different one \
    than before:";
pub const CHANGE: &str = "Change";

/// How many servers a question names.
const NAMED: usize = 10;

pub fn delete_question(name: &str) -> String {
    format!("Delete \"{name}\"?")
}

/// What goes with a folder. The folder itself is not counted.
pub fn delete_text(is_folder: bool, folders: usize, servers: usize) -> String {
    let inside = [
        (folders, "folder", "folders"),
        (servers, "server", "servers"),
    ];
    let inside: Vec<_> = inside
        .into_iter()
        .filter(|(count, ..)| *count > 0)
        .map(|(count, one, many)| format!("{count} {}", if count == 1 { one } else { many }))
        .collect();
    match (is_folder, inside.is_empty()) {
        (true, false) => format!(
            "{} in it will be deleted too, with their saved passwords. This cannot be undone.",
            inside.join(" and ")
        ),
        (true, true) => "The folder is empty. This cannot be undone.".to_owned(),
        (false, _) => "Its saved password goes with it. This cannot be undone.".to_owned(),
    }
}

/// The first ones, and how many there are after them.
pub fn some_of(mut names: Vec<String>) -> Vec<String> {
    let more = names.len().saturating_sub(NAMED);
    if more > 0 {
        names.truncate(NAMED);
        names.push(format!("and {more} more"));
    }
    names
}

pub fn copy_question(name: &str) -> String {
    format!("Copy the password of \"{name}\"?")
}

pub const COPY_TEXT: &str =
    "Other programs can read the clipboard. It is cleared after 30 seconds.";

pub fn password_comes_from(folder: &str) -> String {
    format!("The password comes from the folder \"{folder}\".")
}

pub fn no_changed_key(address: &str) -> String {
    format!(
        "{address} has not shown another key since mRemoteX was started. Connect first: if the \
         key has changed, you can replace it then."
    )
}

pub fn command_failed(error: &CommandError) -> String {
    match error {
        CommandError::BadHost => BAD_HOST.to_owned(),
        CommandError::BadPort => BAD_PORT.to_owned(),
        CommandError::EmptyName => NO_NAME.to_owned(),
        CommandError::NoSuchNode => "It is not there any more.".to_owned(),
        CommandError::TooDeep => "Not done: the folders would be nested too deeply.".to_owned(),
        CommandError::BadPassword => {
            "The password was not saved: it must be one line of at most 4096 bytes.".to_owned()
        }
        error => format!("Not done: {error}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_counts_what_goes() {
        assert!(delete_text(true, 2, 14).starts_with("2 folders and 14 servers in it"));
        assert!(delete_text(true, 1, 1).starts_with("1 folder and 1 server in it"));
        assert!(delete_text(true, 0, 3).starts_with("3 servers in it"));
        assert!(delete_text(true, 0, 0).starts_with("The folder is empty"));
        assert!(!delete_text(false, 0, 0).contains("in it"));
    }

    #[test]
    fn a_long_list_is_cut_and_says_so() {
        let names = |count: usize| (0..count).map(|n| n.to_string()).collect();
        assert_eq!(some_of(names(10)).len(), 10);
        let cut = some_of(names(12));
        assert_eq!((cut.len(), &*cut[10]), (11, "and 2 more"));
    }
}
