//! Which shells this computer has.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::wsl;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LocalShell {
    /// Stays the same between starts of the program: "powershell", "wsl:Ubuntu".
    pub id: String,
    pub name: String,
    /// The full path, without quotes.
    pub program: PathBuf,
    pub args: Vec<String>,
}

/// What the list of shells depends on.
pub trait System {
    /// An environment variable.
    fn variable(&self, name: &str) -> Option<OsString>;
    fn is_file(&self, path: &Path) -> bool;
    /// What `wsl.exe --list --quiet` prints. Nothing if it fails or does not end.
    fn wsl_list(&self, wsl: &Path) -> Option<Vec<u8>>;
}

pub struct ThisComputer;

impl System for ThisComputer {
    fn variable(&self, name: &str) -> Option<OsString> {
        std::env::var_os(name)
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn wsl_list(&self, wsl: &Path) -> Option<Vec<u8>> {
        wsl::list(wsl)
    }
}

/// The shells that exist here. Can take 5 seconds, because it asks WSL for its
/// distributions: do not call it on the thread of the window.
///
/// Programs come only from the folders of Windows and never from `PATH`, where another
/// program could have put its own `cmd.exe`.
pub fn installed_shells(system: &dyn System) -> Vec<LocalShell> {
    let mut shells = Vec::new();
    let mut add = |id: &str, name: &str, program: PathBuf| {
        if system.is_file(&program) {
            shells.push(LocalShell {
                id: id.to_owned(),
                name: name.to_owned(),
                program,
                args: Vec::new(),
            });
        }
    };
    let system32 = folder(system, "SystemRoot").map(|windows| windows.join("System32"));
    if let Some(system32) = &system32 {
        let program = ["WindowsPowerShell", "v1.0", "powershell.exe"];
        add(
            "powershell",
            "Windows PowerShell",
            system32.join(PathBuf::from_iter(program)),
        );
    }
    if let Some(programs) = folder(system, "ProgramFiles") {
        let program = ["PowerShell", "7", "pwsh.exe"];
        add(
            "pwsh",
            "PowerShell 7",
            programs.join(PathBuf::from_iter(program)),
        );
    }
    if let Some(system32) = &system32 {
        add("cmd", "Command Prompt", system32.join("cmd.exe"));
        shells.extend(distributions(system, &system32.join("wsl.exe")));
    }
    shells
}

/// An absolute folder: a relative one would depend on the current folder.
fn folder(system: &dyn System, variable: &str) -> Option<PathBuf> {
    let folder = PathBuf::from(system.variable(variable)?);
    folder.is_absolute().then_some(folder)
}

fn distributions(system: &dyn System, wsl: &Path) -> Vec<LocalShell> {
    if !system.is_file(wsl) {
        return Vec::new();
    }
    let list = system.wsl_list(wsl).unwrap_or_default();
    let names = wsl::parse_wsl_list(&list).into_iter();
    names
        .map(|name| LocalShell {
            id: format!("wsl:{name}"),
            program: wsl.to_owned(),
            // The home folder of the user there. "~" has to be the first argument.
            args: vec!["~".to_owned(), "-d".to_owned(), name.clone()],
            name,
        })
        .collect()
}

#[cfg(test)]
mod tests;
