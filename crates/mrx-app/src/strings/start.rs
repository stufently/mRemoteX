//! Why the program does not start, or ends.

use std::fmt::Display;

use crate::system::NoDataDir;

pub fn window_open_failed(error: impl Display) -> String {
    format!("mRemoteX could not open its window and will close.\n\n{error:#}")
}

pub fn no_runtime(error: impl Display) -> String {
    format!("mRemoteX could not start its network threads and will close.\n\n{error}")
}

pub fn no_dll_rule(error: impl Display) -> String {
    format!("mRemoteX could not keep foreign DLLs out and will close.\n\n{error}")
}

pub fn no_data_dir(error: &NoDataDir) -> String {
    let reason = match error {
        NoDataDir::Exe(error) => format!("Windows does not say where the program is: {error}"),
        NoDataDir::Portable(error) => {
            format!("It cannot check if portable.txt is next to the program: {error}")
        }
        NoDataDir::AppData => "The variable APPDATA does not name a folder.".to_owned(),
    };
    format!("mRemoteX does not know where its data is and will close.\n\n{reason}")
}

pub fn internal_error(location: impl Display) -> String {
    format!("mRemoteX ran into an internal error.\n\nLocation: {location}")
}

#[expect(dead_code, reason = "the start of task 12 shows it")]
pub const SECRETS_UNREADABLE: &str = "Windows cannot open the saved passwords. \
    This happens after a move to another computer or account.";
