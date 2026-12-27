//! After an import from mRemoteNG: which folders need a key.

use super::import_report::count;

pub const PUTTY_KEYS: &str = "mRemoteNG keeps PuTTY keys outside of this file.";
pub const CHOOSE_KEYS: &str = "These folders have new servers without a password. Choose a key for \
    a folder, and they log in with it. Servers that came with a password go on using that. The \
    program asks before the login of any server changes.";
pub const CHOOSE_KEY: &str = "Choose key…";
pub const FOLDER_IS_GONE: &str = "This folder is not there any more.";
pub const KEY_IS_NOT_USED: &str = "Not used: the login is with a password.";

pub fn folder_without_passwords(name: &str, servers: usize) -> String {
    format!("{name}: {}", count(servers, "server", "servers"))
}

/// For a screen reader: there is a button for each folder.
pub fn choose_key_for(name: &str) -> String {
    format!("Choose key for {name}…")
}

pub fn key_now(path: &str, more: usize) -> String {
    match more {
        0 => format!("Key now: {path}"),
        more => format!("Key now: {path} and {more} more"),
    }
}

pub fn more_key_folders(number: usize) -> String {
    format!("and {number} more. Set their key in the properties of each.")
}

pub fn servers_without_folder(number: usize) -> String {
    match number {
        1 => "1 server without a password is in no imported folder. Set its key in its properties."
            .to_owned(),
        number => format!(
            "{number} servers without a password are in no imported folder. Set their key in the \
             properties of each."
        ),
    }
}

pub fn replace_folder_key(name: &str) -> String {
    format!("Replace the key of \"{name}\"?")
}

pub const REPLACE_FOLDER_KEY_TEXT: &str = "The new key takes the place of this one. A saved \
    passphrase goes with the old key. Other keys of the folder stay.";
