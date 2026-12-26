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

    /// `to` is the place without the moved tab. The active tab stays the same one.
    pub fn move_tab(&mut self, from: usize, to: usize) {
        if from.max(to) >= self.tabs.len() {
            return;
        }
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.active = match self.active {
            active if active == from => to,
            active => {
                let without = active - usize::from(from < active);
                without + usize::from(to <= without)
            }
        };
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
mod tests;
