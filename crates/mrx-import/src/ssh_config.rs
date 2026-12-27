//! `~/.ssh/config` of OpenSSH, with the files it includes. A server gets what `ssh` would
//! use. No command out of the file is ever run, and no key file is opened.

mod config;
mod expand;
mod glob;
mod include;
mod lines;
mod nodes;
mod read;
mod resolve;
mod server;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::contents::Contents;

/// The texts quote nothing out of the file.
#[derive(Clone, Copy, PartialEq, Eq, Debug, thiserror::Error)]
pub enum SshConfigError {
    #[error("the file cannot be read")]
    Unreadable,
    #[error("the file is too big, together with the files it includes")]
    TooBig,
    #[error("the files include each other too many times")]
    TooDeep,
    /// In an included file: the line of the `Include` in the file that was opened.
    #[error("the file is damaged at line {line}")]
    Damaged { line: u32 },
}

/// The account whose file it is. No `Debug`: `env` can hold secrets.
pub struct Machine {
    pub home: PathBuf,
    pub user: String,
    /// All variables, if that is easier: only the ones for folders and users are looked at.
    pub env: BTreeMap<String, String>,
}

impl Machine {
    /// Where `ssh` keeps its files.
    fn ssh_dir(&self) -> PathBuf {
        self.home.join(".ssh")
    }
}

/// Reads all files at once, so do not call it in the thread of the window.
pub fn read_ssh_config(path: &Path, machine: &Machine) -> Result<Contents, SshConfigError> {
    nodes::contents(&read::read(path, machine)?, machine)
}
