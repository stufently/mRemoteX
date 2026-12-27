//! The user and the command: settings that can be empty.

use super::super::entries::Entry;
use super::Setting;

pub(super) struct Texts<'a> {
    setting: Setting,
    /// As each entry has it in the file.
    texts: Vec<&'a str>,
    /// What each entry writes itself. Some(""): none, whatever is above.
    own: Vec<Option<&'a str>>,
}

impl<'a> Texts<'a> {
    pub(super) fn of(
        entries: &'a [Entry<'a>],
        setting: Setting,
        text: fn(&'a Entry<'a>) -> &'a str,
    ) -> Self {
        let texts: Vec<_> = entries.iter().map(text).collect();
        let mut own = Vec::with_capacity(entries.len());
        // What the tree would give to somebody in the entry.
        let mut given: Vec<&str> = Vec::with_capacity(entries.len());
        for (number, entry) in entries.iter().enumerate() {
            let above = entry.parent.map_or("", |folder| given[folder]);
            let must_say_none = if entry.is_folder() {
                setting.is_used[number]
            } else {
                !above.is_empty()
            };
            let written = setting
                .is_own(number)
                .then_some(texts[number])
                .filter(|text| !text.is_empty() || must_say_none);
            own.push(written);
            given.push(written.unwrap_or(above));
        }
        Self {
            setting,
            texts,
            own,
        }
    }

    pub(super) fn own(&self, number: usize) -> Option<String> {
        self.own[number].map(str::to_owned)
    }

    /// What counts for the entry in the file. None: it is empty.
    pub(super) fn value(&self, number: usize) -> Option<String> {
        let text = self.texts[self.setting.from[number]];
        (!text.is_empty()).then(|| text.to_owned())
    }
}
