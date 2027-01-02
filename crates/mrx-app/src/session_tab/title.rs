//! The title of a tab.

use gpui_kit::SharedString;

use super::SessionTab;
use crate::strings;
use crate::tabs::tab_title;

impl SessionTab {
    /// Takes over the title that the server or the shell has set. That of a server stands after the
    /// name of the connection: a program there says what it likes.
    pub fn update_title(&mut self) {
        let title = {
            let model = self.shared.model.lock();
            model.title().and_then(|title| self.program_title(title))
        };
        let name = tab_title(&self.origin.name);
        self.title = match (name, title) {
            (Some(name), Some(title)) if !self.is_local() && !has_name(&title, &name) => {
                strings::named_title(&name, &title)
            }
            (name, title) => title.or(name).unwrap_or_default(),
        }
        .into();
    }

    /// Under the pointer: the title can be cut, and it has no address.
    pub fn hint(&self) -> SharedString {
        let name = self.origin.name.as_str();
        match &self.origin.host {
            Some(host) => strings::tab_hint(name, &strings::address(host)).into(),
            None => name.to_owned().into(),
        }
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

/// How many letters of a title a tab shows at least.
const SEEN: usize = 20;

/// Where a person sees it on the tab, or right at the start, which is as good as in front. It must be
/// a word of its own: "web-01" is not in "web-010" or "web-01-old". Programs like to change the size
/// of its letters.
fn has_name(title: &str, name: &str) -> bool {
    let (title, name) = (title.to_lowercase(), name.to_lowercase());
    let is_part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || "-_".contains(c));
    title.match_indices(&name).any(|(start, _)| {
        let (before, rest) = title.split_at(start);
        let is_seen = start == 0 || before.chars().count() + name.chars().count() <= SEEN;
        is_seen
            && !is_part(before.chars().next_back())
            && !is_part(rest[name.len()..].chars().next())
    })
}
