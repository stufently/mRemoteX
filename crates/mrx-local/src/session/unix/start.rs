//! What the terminal library has to know to start a shell.

use std::collections::HashMap;
use std::io;

use alacritty_terminal::event::WindowSize;
use alacritty_terminal::tty::{Options, Shell};

use super::super::options;
use crate::shells::LocalShell;

pub(super) fn start_options(shell: &LocalShell) -> io::Result<Options> {
    options::check(&shell.program)?;
    let program = shell.program.to_str();
    let program =
        program.ok_or_else(|| io::Error::other("the path of the program is not valid"))?;
    Ok(Options {
        shell: Some(Shell::new(program.to_owned(), shell.args.clone())),
        working_directory: options::home(),
        drain_on_exit: true,
        env: HashMap::from([(options::TERM.0.to_owned(), options::TERM.1.to_owned())]),
    })
}

pub(super) fn window_size(size: (u16, u16)) -> WindowSize {
    // The library stops the program on an error.
    let (cols, rows) = options::possible(size);
    WindowSize {
        num_lines: rows,
        num_cols: cols,
        // Unknown.
        cell_width: 0,
        cell_height: 0,
    }
}
