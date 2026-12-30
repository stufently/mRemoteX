//! The title of a tab.

use super::SessionTab;
use crate::tabs::tab_title;

impl SessionTab {
    /// Takes over the title that the server or the shell has set.
    pub fn update_title(&mut self) {
        let title = {
            let model = self.shared.model.lock();
            model.title().and_then(|title| self.program_title(title))
        };
        let title = title.or_else(|| tab_title(&self.origin.name));
        self.title = title.unwrap_or_default().into();
    }

    /// The title that a program has set. A console begins with the path of the shell, and
    /// the name says more in less room.
    fn program_title(&self, title: &str) -> Option<String> {
        let rest = self.program.as_ref().and_then(|program| {
            let (start, rest) = title.split_at_checked(program.len())?;
            start.eq_ignore_ascii_case(program).then_some(rest)
        });
        match rest {
            Some(rest) => tab_title(&format!("{}{rest}", self.origin.name)),
            None => tab_title(title),
        }
    }
}
