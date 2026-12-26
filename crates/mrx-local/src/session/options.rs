//! What the terminal library has to know to start a shell.

use std::collections::HashMap;
use std::io;

use alacritty_terminal::event::WindowSize;
use alacritty_terminal::tty::{Options, Shell};

use crate::shells::LocalShell;

/// The same as in an SSH session, which has no COLORTERM either.
const TERM: &str = "xterm-256color";

pub(super) fn options(shell: &LocalShell) -> io::Result<Options> {
    let program = shell.program.to_str().filter(|path| !path.contains('"'));
    let program =
        program.ok_or_else(|| io::Error::other("the path of the program is not valid"))?;
    // On Windows the library leaves a pseudo console behind if the program does not start.
    if !shell.program.is_file() {
        return Err(io::Error::other("the program was not found"));
    }
    // The library does not quote it, and Windows would try "C:\Program.exe" first.
    #[cfg(windows)]
    let program = &format!("\"{program}\"");
    Ok(Options {
        shell: Some(Shell::new(program.to_owned(), shell.args.clone())),
        // Otherwise the shell would start in the folder of this program.
        working_directory: std::env::home_dir().filter(|home| home.is_dir()),
        drain_on_exit: true,
        env: HashMap::from([("TERM".to_owned(), TERM.to_owned())]),
        #[cfg(windows)]
        escape_args: true,
    })
}

/// Windows knows only sizes from 1 to 32767, and the library stops on an error.
pub(super) fn window_size((cols, rows): (u16, u16)) -> WindowSize {
    let limit = |cells: u16| cells.clamp(1, i16::MAX as u16);
    WindowSize {
        num_lines: limit(rows),
        num_cols: limit(cols),
        // Unknown.
        cell_width: 0,
        cell_height: 0,
    }
}
