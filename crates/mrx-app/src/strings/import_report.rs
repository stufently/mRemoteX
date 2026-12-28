//! What the import tells about a file: how much is new, and what was left out or changed.

use std::cmp::Reverse;
use std::collections::BTreeMap;

pub const IMPORT_REPORT: &str = "What is in the file";
/// How many protocols a line names.
const NAMED: usize = 5;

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

/// By protocol, whose names must be short and safe to show. The most frequent ones are named.
pub fn import_foreign(protocols: &BTreeMap<String, usize>) -> String {
    let mut protocols: Vec<_> = protocols.iter().collect();
    // Those that are as frequent stay in the order of their names.
    protocols.sort_by_key(|&(_, &number)| Reverse(number));
    let more = protocols.len().saturating_sub(NAMED);
    let named = protocols.iter().take(NAMED);
    let named: Vec<_> = named
        .map(|(protocol, number)| format!("{number} {protocol}"))
        .collect();
    let named = named.join(", ");
    let more = match more {
        0 => String::new(),
        more => format!(" and {}", count(more, "more kind", "more kinds")),
    };
    format!("Greyed out: {named}{more} (kept in the tree, cannot be opened)")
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

/// Without one no connection begins. The server can say itself that it has none, and then a user
/// of its folder does not help.
pub fn import_no_user(number: usize) -> String {
    let who = count(number, "server comes", "servers come");
    format!("{who} without a user. To connect, set one in the properties of the server itself.")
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

    #[test]
    fn five_protocols_are_named_and_the_rest_counted() {
        for (names, listed) in [
            ("A B B", "2 B, 1 A"),
            ("E D C B A", "1 A, 1 B, 1 C, 1 D, 1 E"),
            ("F F E D C B A", "2 F, 1 A, 1 B, 1 C, 1 D and 1 more kind"),
            ("G F E D C B A", "1 A, 1 B, 1 C, 1 D, 1 E and 2 more kinds"),
        ] {
            let mut protocols = BTreeMap::new();
            for name in names.split(' ') {
                *protocols.entry(name.to_owned()).or_default() += 1;
            }
            let text = format!("Greyed out: {listed} (kept in the tree, cannot be opened)");
            assert_eq!(import_foreign(&protocols), text);
        }
    }
}
