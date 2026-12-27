//! What the import tells about a file: how much is new, and what was left out or changed.

use std::collections::BTreeMap;

pub const IMPORT_REPORT: &str = "What is in the file";

pub(super) fn count(number: usize, one: &str, many: &str) -> String {
    format!("{number} {}", if number == 1 { one } else { many })
}

/// `is_done`: after the import.
pub fn import_added(is_done: bool, folders: usize, servers: usize) -> String {
    let title = if is_done { "Added" } else { "Will be added" };
    let folders = count(folders, "folder", "folders");
    format!(
        "{title}: {folders}, {}",
        count(servers, "server", "servers")
    )
}

/// By protocol, whose names must be safe to show.
pub fn import_foreign(protocols: &BTreeMap<String, usize>) -> String {
    let protocols = protocols.iter();
    let protocols: Vec<_> = protocols
        .map(|(protocol, number)| format!("{number} {protocol}"))
        .collect();
    let protocols = protocols.join(", ");
    format!("Greyed out: {protocols} (kept in the tree, cannot be opened)")
}

pub fn import_known(known: usize, filled: usize) -> String {
    match filled {
        0 => format!("Already here: {known} (not changed)"),
        filled => format!("Already here: {known} ({filled} without a password get the saved one)"),
    }
}

pub fn import_passwords(passwords: usize) -> String {
    format!("With a saved password: {passwords}")
}

pub fn import_skipped(number: usize) -> String {
    format!("Skipped: {number}")
}

pub const NO_ADDRESS: &str = "no address";
pub const BAD_ADDRESS: &str = "the address is not valid";
pub const BAD_PROTOCOL: &str = "the name of its protocol is too long";
pub const TOO_DEEP: &str = "nested too deeply";

/// A row with a command: whose it is, and all of it.
pub fn import_row(name: &str, what: &str) -> String {
    format!("{name}: {what}")
}

pub fn other_folder_password(number: usize) -> String {
    let who = count(number, "connection asks", "connections ask");
    format!("{who} for a password: the folder in the tree has another password or user now.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_agree_with_their_words() {
        assert_eq!(
            import_added(false, 1, 2),
            "Will be added: 1 folder, 2 servers"
        );
        assert_eq!(import_added(true, 0, 1), "Added: 0 folders, 1 server");
        assert_eq!(import_known(12, 0), "Already here: 12 (not changed)");
        let filled = "Already here: 12 (3 without a password get the saved one)";
        assert_eq!(import_known(12, 3), filled);
    }
}
