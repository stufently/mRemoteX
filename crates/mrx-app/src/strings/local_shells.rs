//! Shells of this computer.

use mrx_local::LocalShell;

use crate::visible::visible_text;

pub const NEW_SHELL: &str = "Open a local shell";
pub const LOCAL_SHELL: &str = "Local shell";
pub const LOOKING_FOR_SHELLS: &str = "Looking for the shells of this computer…";
pub const NO_SHELLS: &str = "No shell was found on this computer";
pub const SHELL_NOT_STARTED_YET: &str = "Not started yet";
pub const LOOKING_FOR_SHELL: &str = "Looking for this shell…";
pub const SHELL_RUNS: &str = "Running";
pub const START_SHELL: &str = "Start";
pub const START_SHELL_AGAIN: &str = "Start again";
pub const SHELL_BROKE: &str = "The shell has ended because of an internal error";

/// The name of a shell in the menu and on its tab.
pub fn shell_name(shell: &LocalShell) -> String {
    let name = visible_text(&shell.name);
    match shell.id.starts_with("wsl:") {
        true => format!("WSL: {name}"),
        false => name,
    }
}

/// `code` as Windows gives it. None: nobody knows it.
pub fn shell_ended(code: Option<i32>) -> String {
    match code {
        Some(code) => format!("The shell has ended (code {code})"),
        None => "The shell has ended".to_owned(),
    }
}

pub fn shell_failed(reason: &str) -> String {
    let reason = visible_text(reason);
    format!("The shell did not start: {}", reason.trim_end_matches('.'))
}

/// `id` tells whether it is a distribution: then a silent WSL looks the same.
pub fn shell_not_found(id: &str, name: &str) -> String {
    match id.starts_with("wsl:") {
        true => format!("{name} was not found: it is not installed any more, or WSL is silent"),
        false => format!("{name} is not installed any more"),
    }
}

/// The last line of a terminal whose shell is over for this reason.
pub fn start_again_line(reason: &str) -> String {
    format!("{reason}. Press Enter to start it again, Ctrl+D to close the tab.")
}

/// The same if there was no shell.
pub fn try_again_line(reason: &str) -> String {
    format!("{reason}. Press Enter to try again, Ctrl+D to close the tab.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shell_says_how_it_ended() {
        let line = |code| start_again_line(&shell_ended(code));
        let again = "Press Enter to start it again, Ctrl+D to close the tab.";
        assert_eq!(
            line(Some(0)),
            format!("The shell has ended (code 0). {again}")
        );
        // Ctrl+C in cmd.exe.
        let code = Some(0xC000_013A_u32.cast_signed());
        let expected = format!("The shell has ended (code -1073741510). {again}");
        assert_eq!(line(code), expected);
        assert_eq!(line(None), format!("The shell has ended. {again}"));
        assert_eq!(
            try_again_line(&shell_failed("Access\u{202e} is denied. (os error 5)")),
            "The shell did not start: Access\u{fffd} is denied. (os error 5). \
             Press Enter to try again, Ctrl+D to close the tab."
        );
    }

    #[test]
    fn a_distribution_is_named_with_wsl() {
        let shell = |id: &str, name: &str| LocalShell {
            id: id.to_owned(),
            name: name.to_owned(),
            program: "wsl.exe".into(),
            args: Vec::new(),
        };
        assert_eq!(
            shell_name(&shell("cmd", "Command Prompt")),
            "Command Prompt"
        );
        let name = shell_name(&shell("wsl:x", "Ubuntu\u{202e}"));
        assert_eq!(name, "WSL: Ubuntu\u{fffd}");
    }
}
