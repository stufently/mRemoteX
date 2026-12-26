//! The screen of a tab, for tests.

use super::SessionTab;

impl SessionTab {
    /// As if the server had sent this.
    pub fn show(&self, text: &str) {
        self.shared.model.lock().feed(text.as_bytes());
    }

    /// As the wheel does it.
    pub fn scroll_up(&self, lines: i32) {
        self.shared.model.lock().scroll_lines(lines);
    }

    /// Everything on the screen that is not empty.
    pub fn lines(&self) -> Vec<String> {
        let screen = self.shared.model.lock().screen();
        let rows = 0..self.measure().1.rows;
        let lines = rows.map(|row| screen.line_text(row).trim_end().to_owned());
        lines.filter(|line| !line.is_empty()).collect()
    }
}
