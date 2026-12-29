//! The last picture of a program that draws on the whole screen, after a loss of the connection.

use mrx_term::{GridSize, TerminalModel};

/// The picture is on the screen, and the last row belongs to the window. The cursor is there too.
#[derive(Default)]
pub(super) struct Picture {
    line: String,
}

impl Picture {
    /// Call it when the modes of the program are off already.
    pub fn keep(model: &mut TerminalModel) -> Self {
        model.feed(b"\x1b[999;1H");
        Self::default()
    }

    /// Takes the place of the line before.
    pub fn write_line(&mut self, model: &mut TerminalModel, line: &str) {
        line.clone_into(&mut self.line);
        self.draw(model);
    }

    /// As much of the picture stays as there is room for, and rather its lower lines.
    pub fn resize(&self, model: &mut TerminalModel, size: GridSize) {
        model.feed(b"\x1b[2K");
        let (screen, rows) = (model.screen(), model.size().rows);
        let is_used = |row: &u16| !screen.line_text(*row).trim_end().is_empty();
        let used = (0..rows).rev().find(is_used).map_or(0, |row| row + 1);
        // The library keeps the line of the cursor, which is the first free one now.
        model.feed(format!("\x1b[{};1H", used + 1).as_bytes());
        model.resize(size);
        self.draw(model);
    }

    /// A line that wraps would push the picture up.
    fn draw(&self, model: &mut TerminalModel) {
        model.feed(b"\x1b[2K\x1b[999;1H\x1b[2K\x1b[?7l");
        model.feed(self.line.as_bytes());
        model.feed(b"\x1b[?7h");
    }
}
