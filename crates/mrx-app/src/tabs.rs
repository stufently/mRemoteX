//! The open tabs and which of them is shown.

use crate::visible::visible;

const MAX_TITLE: usize = 40;

pub struct TabList<T> {
    tabs: Vec<T>,
    /// Less than the number of tabs, or 0 without tabs.
    active: usize,
}

impl<T> Default for TabList<T> {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            active: 0,
        }
    }
}

impl<T> TabList<T> {
    /// Adds the tab at the end and shows it.
    pub fn push(&mut self, tab: T) {
        self.tabs.push(tab);
        self.active = self.tabs.len() - 1;
    }

    /// Removes the tab. The one that takes its place becomes active, or the last.
    pub fn close(&mut self, index: usize) -> Option<T> {
        if index >= self.tabs.len() {
            return None;
        }
        let tab = self.tabs.remove(index);
        if index < self.active || self.active == self.tabs.len() {
            self.active = self.active.saturating_sub(1);
        }
        Some(tab)
    }

    pub fn next(&mut self) {
        self.step(1);
    }

    pub fn prev(&mut self) {
        self.step(self.tabs.len().saturating_sub(1));
    }

    fn step(&mut self, by: usize) {
        if !self.tabs.is_empty() {
            self.active = (self.active + by) % self.tabs.len();
        }
    }

    pub fn active(&self) -> Option<usize> {
        (!self.tabs.is_empty()).then_some(self.active)
    }

    pub fn activate(&mut self, index: usize) {
        if index < self.tabs.len() {
            self.active = index;
        }
    }

    pub fn active_tab(&self) -> Option<&T> {
        self.tabs.get(self.active)
    }

    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.tabs.iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.tabs.iter_mut()
    }

    pub fn clear(&mut self) {
        self.tabs.clear();
        self.active = 0;
    }
}

/// Makes a text from the server or the form fit for a tab. `None` if nothing
/// visible is left.
pub fn tab_title(text: &str) -> Option<String> {
    let visible: String = text
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !is_invisible(*c))
        .collect();
    let mut chars = visible.trim().chars();
    let mut title: String = chars.by_ref().take(MAX_TITLE).collect();
    if chars.next().is_some() {
        title.push('…');
    }
    (!title.is_empty()).then_some(title)
}

/// Control characters and those that hide or reorder the text around them. A title has little
/// room, so they go without a mark.
fn is_invisible(c: char) -> bool {
    visible(c) != c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tabs(names: &str) -> TabList<char> {
        let mut tabs = TabList::default();
        names.chars().for_each(|name| tabs.push(name));
        tabs
    }

    #[test]
    fn tabs_wrap_in_visible_order() {
        let mut tabs = tabs("abc");
        assert_eq!(tabs.active(), Some(2), "a new tab is shown");
        let mut walk = |step: fn(&mut TabList<char>)| {
            step(&mut tabs);
            tabs.active()
        };
        assert_eq!([0; 4].map(|_| walk(TabList::next)), [0, 1, 2, 0].map(Some));
        assert_eq!([0; 4].map(|_| walk(TabList::prev)), [2, 1, 0, 2].map(Some));
    }

    #[test]
    fn closing_active_tab_selects_neighbour() {
        let mut tabs = tabs("abcd");
        tabs.prev();
        // The tab that takes the place of the closed one.
        assert_eq!(tabs.close(2), Some('c'));
        assert_eq!(tabs.active(), Some(2));
        // There is none after the last one.
        assert_eq!(tabs.close(2), Some('d'));
        assert_eq!(tabs.active(), Some(1));
        // Another tab closes: the same one stays active.
        assert_eq!(tabs.close(0), Some('a'));
        assert_eq!(tabs.active(), Some(0));
        assert_eq!(tabs.close(1), None);
        assert_eq!(tabs.active(), Some(0));
    }

    #[test]
    fn closing_last_tab_leaves_none() {
        let mut tabs = tabs("a");
        assert_eq!(tabs.active(), Some(0));
        assert_eq!(tabs.close(0), Some('a'));
        assert_eq!(tabs.active(), None);
        tabs.next();
        tabs.prev();
        assert_eq!(tabs.active(), None);
        assert_eq!(tabs.close(0), None);
    }

    #[test]
    fn titles_are_short_and_visible() {
        assert_eq!(tab_title("admin@web: ~").as_deref(), Some("admin@web: ~"));
        let hostile = " a\x1b[31m\u{9b}\u{202e}b\r\nc\u{200b} ";
        assert_eq!(tab_title(hostile).as_deref(), Some("a[31mb  c"));
        let isolates = "a\u{2066}b\u{2067}c\u{2068}d\u{2069}";
        assert_eq!(tab_title(isolates).as_deref(), Some("abcd"));
        // Tags are copies of ASCII that nobody sees.
        assert_eq!(tab_title("a\u{e0041}b").as_deref(), Some("ab"));
        assert_eq!(tab_title("\x07 \u{feff}"), None);
        let long = tab_title(&"ж".repeat(1000)).unwrap();
        assert_eq!(long, format!("{}…", "ж".repeat(MAX_TITLE)));
    }
}
