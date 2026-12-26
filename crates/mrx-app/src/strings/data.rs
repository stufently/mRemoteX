//! The data folder.

use std::fmt::Display;
use std::path::Path;

use mrx_store::{DataFile, Problem, copy_name};

use crate::saver::NotReady;

pub const NO_DATA_DIR: &str = "mRemoteX cannot keep the keys of servers, so it does not connect: \
    the variable APPDATA does not name a folder.";
pub const DATA_FOLDER_IN_USE: &str = "This data folder is in use by another copy of mRemoteX";
pub const SAVING_BROKE: &str = "an internal error has stopped the saving of data, \
    start mRemoteX again";
pub const NOT_SAVED_IN_TIME: &str = "The disk does not answer, so mRemoteX could not save \
    its last changes. It closes without them.";

pub fn opening_data(folder: &Path) -> String {
    format!(
        "Reading your data. mRemoteX can connect as soon as this is done.\nFolder: {}",
        folder.display()
    )
}

pub fn no_saver(error: impl Display) -> String {
    format!("mRemoteX does not connect, because it could not start to read its data: {error}")
}

pub fn opening_broke(folder: &Path) -> String {
    unusable("an internal error stopped the reading", folder)
}

/// Every reason here leaves the files as they are. The program does not choose for the user.
pub fn data_unusable(reason: &NotReady, folder: &Path) -> String {
    let good_copy = |file: DataFile| {
        let copy = copy_name(file.name());
        format!("There is a previous copy, {copy}, but mRemoteX does not use it on its own")
    };
    let reason = match reason {
        NotReady::Error(error) => error.to_string(),
        NotReady::MasterPassword => {
            "it has a master password, and this version cannot ask for it yet".to_owned()
        }
        NotReady::Problem(Problem::Missing { file }) => {
            format!("{} is missing. {}", file.name(), good_copy(*file))
        }
        NotReady::Problem(Problem::Damaged {
            file,
            previous_copy,
        }) => {
            let damaged = format!("{} is damaged", file.name());
            match previous_copy {
                true => format!("{damaged}. {}", good_copy(*file)),
                false => damaged,
            }
        }
    };
    unusable(&reason, folder)
}

fn unusable(reason: &str, folder: &Path) -> String {
    format!(
        "mRemoteX does not connect, because it cannot use its data: {reason}.\nFolder: {}",
        folder.display()
    )
}
