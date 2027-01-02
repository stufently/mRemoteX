//! The properties of a folder or a server.

pub const PROPERTIES: &str = "Properties";
pub const HIDE_PROPERTIES: &str = "Hide the properties";
pub const SHOW_PROPERTIES: &str = "Show the properties";

/// The two parts of a switch. Without a folder around it a node inherits nothing.
pub fn own(in_folder: bool) -> &'static str {
    match in_folder {
        true => "Own",
        false => "Custom",
    }
}

pub fn inherit(in_folder: bool) -> &'static str {
    match in_folder {
        true => "Inherit",
        false => "Default",
    }
}

pub const PROPERTY_NAME: &str = "Name";
pub const PROPERTY_HOST: &str = "Host";
pub const PROPERTY_TYPE: &str = "Type";
pub const PROPERTY_DESCRIPTION: &str = "Description";
pub const PROPERTY_PORT: &str = "Port";
pub const PROPERTY_USER: &str = "User";
pub const PROPERTY_AUTH: &str = "Login with";
pub const PROPERTY_KEY: &str = "Key file";
pub const PROPERTY_PASSWORD: &str = "Password";
pub const PROPERTY_PASSPHRASE: &str = "Passphrase of the key";
pub const PROPERTY_COMMAND: &str = "Command after login";
pub const PROPERTY_KEEPALIVE: &str = "Keepalive, seconds (0: off)";
pub const COMMAND_IS_PLAIN_TEXT: &str = "This is plain text. Do not put passwords here.";
pub const NOT_SELECTED: &str = "Select a folder or a server to see its properties.";

pub const WITH_PASSWORD: &str = "Password";
pub const WITH_KEY: &str = "Key file";
pub const ASK_EVERY_TIME: &str = "Ask every time";
pub const SAVED: &str = "Saved";
pub const SAVED_IS_MISSING: &str = "Ask every time: the saved one is missing";
pub const CHANGE_SECRET: &str = "Change…";
pub const REMOVE: &str = "Remove";
pub const BROWSE: &str = "Browse…";
pub const TYPE_AND_ENTER: &str = "Type it and press Enter";
pub const NOTHING_SET: &str = "not set";
pub const BAD_KEEPALIVE: &str = "Enter a number of seconds. 0 turns it off.";
pub const NO_FILE_DIALOG: &str = "The window for choosing a file could not be opened.";

/// Where the field can be out of sight.
pub fn of_field(label: &str, problem: &str) -> String {
    format!("{label}: {problem}")
}

/// The user has gone on to another node.
pub fn field_not_changed(name: &str, label: &str, problem: &str) -> String {
    format!("\"{name}\" was not changed. {}", of_field(label, problem))
}

pub fn secret_waits(what: &str) -> String {
    format!(
        "The {what} was not saved: the host, port, user or key file is not saved yet. \
         Correct that first, then type the {what} again."
    )
}

pub const REMOVE_TEXT: &str = "mRemoteX cannot show it again. This cannot be undone.";

pub fn remove_question(what: &str, name: &str) -> String {
    format!("Remove the saved {what} of \"{name}\"?")
}

pub const THE_PASSWORD: &str = "password";
pub const THE_PASSPHRASE: &str = "passphrase";

/// A value and the folder that it comes from.
pub fn from_folder(value: &str, folder: &str) -> String {
    format!("{value} — from \"{folder}\"")
}

pub fn by_default(value: &str) -> String {
    format!("{value} — default")
}

pub const OTHER_KEYS: &str = "Also tried, in this order";

/// `number`: when the key is tried.
pub fn other_key(number: usize, path: &str) -> String {
    format!("{number}. {path}")
}

/// For a screen reader: there is a button for each key. Two paths can look the same.
pub fn remove_key(number: usize, path: &str) -> String {
    format!("{REMOVE} key {number}: {path}")
}

pub fn and_more(count: usize) -> String {
    format!("and {count} more")
}
