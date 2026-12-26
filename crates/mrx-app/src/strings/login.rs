//! Connecting and the questions of a login. The names and the texts have to be safe to show.

use mrx_core::AddressError;

use crate::main_window::ConnectProblem;

pub const QUICK_CONNECT: &str = "Quick connection";
pub const ADDRESS_EXAMPLE: &str = "Quick connection: user@host:port";
pub const HOST_EXAMPLE: &str = "server.example.com";
pub const CONNECT: &str = "Connect";
pub const CONNECT_AGAIN: &str = "Connect again";
pub const CONNECT_MANY: &str = "Connect ×10";
pub const USER: &str = "User";
pub const NO_USER: &str = "Enter the user.";
pub const KEY_FILE: &str = "Key file (empty: use password)";
pub const SECRET: &str = "Password, or passphrase of the key (empty: ask when it is needed)";
pub const PASSWORD_CLEARED: &str =
    "The password was cleared: with a key file this field is for the passphrase of the key.";
pub const PASSPHRASE_CLEARED: &str =
    "The passphrase was cleared: without a key file this field is for the password.";
pub const SAVE_TO_TREE: &str = "Save to the tree";
pub const SAVE_TO_TREE_TEXT: &str =
    "After the login, without the password. The next login from the tree can save it.";

pub fn quick_title(address: &str) -> String {
    format!("Connect to {address}")
}

pub fn address_error(error: AddressError) -> &'static str {
    match error {
        AddressError::BadUser => {
            "Enter user@host:port. The password is asked for later and does not belong here."
        }
        AddressError::BadHost => "Enter the address of a server: user@host:port.",
        AddressError::BadPort => "The port must be a number from 1 to 65535.",
    }
}

pub fn connect_problem(problem: ConnectProblem) -> &'static str {
    match problem {
        ConnectProblem::Gone => SERVER_IS_GONE,
        ConnectProblem::NoUser => SERVER_HAS_NO_USER,
        ConnectProblem::NoKeyFile => SERVER_HAS_NO_KEY,
    }
}

pub const SERVER_IS_GONE: &str = "Not connected: this server is not in the tree any more.";
pub const SERVER_HAS_NO_USER: &str =
    "Not connected: no user is set. Select the server and enter the user in its properties.";
pub const SERVER_HAS_NO_KEY: &str = "Not connected: the login is with a key file, but none is \
    set. Select the server and choose one in its properties.";

pub const CONTINUE: &str = "Continue";
pub const PASSWORD: &str = "Password";
pub const PASSPHRASE: &str = "Passphrase";
pub const WRONG_LAST_PASSWORD: &str = "The server did not accept the last password.";
pub const WRONG_LAST_PASSPHRASE: &str = "The last passphrase was wrong.";
pub const LOGIN_ENDED: &str = "The login has ended. What you type here goes nowhere.";
pub const SERVER_WRITES: &str = "The server writes the texts below.";
pub const ANSWER: &str = "Answer";
pub const SAVE_PASSWORD: &str = "Save password";
pub const SAVE_PASSPHRASE: &str = "Save passphrase";

pub fn password_title(user: &str, address: &str) -> String {
    format!("Password of {user} at {address}")
}

pub fn passphrase_title(user: &str, address: &str) -> String {
    format!("Passphrase of a key for {user} at {address}")
}

pub fn server_asks_title(user: &str, address: &str) -> String {
    format!("Question for {user} at {address}")
}

/// `number` is the place of the tab in the bar, from 1.
pub fn asking_tab(number: usize, name: &str) -> String {
    format!("Tab {number}: {name}")
}

pub fn key_file(path: &str) -> String {
    format!("Key file: {path}")
}

pub fn password_not_for_folder(folder: &str) -> String {
    format!("For this server only. The one of the folder \"{folder}\" stays as it is.")
}

pub fn passphrase_for_folder(folder: &str) -> String {
    format!("The key belongs to the folder \"{folder}\", so its passphrase is saved there.")
}

pub const PASSWORD_NOT_SAVED: &str =
    "Password not saved: the server or its password was changed during login.";

pub fn not_in_tree(reason: &str) -> String {
    format!("The server was not saved to the tree. {reason}")
}
