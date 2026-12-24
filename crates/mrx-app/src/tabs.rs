//! The open tabs and which of them is shown.

pub struct TabList<T> {
    tabs: Vec<T>,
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
        let _ = tab;
    }

    pub fn close(&mut self, index: usize) -> Option<T> {
        let _ = index;
        None
    }

    pub fn next(&mut self) {}

    pub fn prev(&mut self) {}

    pub fn active(&self) -> Option<usize> {
        (!self.tabs.is_empty()).then_some(self.active)
    }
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
}
