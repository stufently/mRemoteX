//! Which settings a node writes itself and how it logs in. mRemoteNG and the tree inherit
//! alike, with one difference: here an empty setting of a folder lets the one above
//! through. So a folder says "none" itself where somebody inherits that from it.

mod texts;

use mrx_core::{Expect, ExpectedLogin, ExpectedPassword, Props, SecretSource};

use super::entries::Entry;
use super::records::Inherits;
use texts::Texts;

const SSH_PORT: u16 = 22;

pub(super) struct Values<'a> {
    entries: &'a [Entry<'a>],
    port: Setting,
    password: Setting,
    user: Texts<'a>,
    command: Texts<'a>,
}

/// Where a setting comes from, by the number of the entry.
struct Setting {
    /// The entry that has it, which can be the same one.
    from: Vec<usize>,
    /// Does somebody log in with what stands here?
    is_used: Vec<bool>,
}

impl Setting {
    fn of(
        entries: &[Entry],
        inherits: fn(&Inherits) -> bool,
        needs: impl Fn(&Entry) -> bool,
    ) -> Self {
        let mut from = Vec::with_capacity(entries.len());
        let mut is_used = vec![false; entries.len()];
        for (number, entry) in entries.iter().enumerate() {
            let above = entry.parent.filter(|_| inherits(entry.inherits));
            // A folder comes before what is in it.
            let source = above.map_or(number, |folder| from[folder]);
            from.push(source);
            is_used[source] |= needs(entry);
        }
        Self { from, is_used }
    }

    fn is_own(&self, number: usize) -> bool {
        self.from[number] == number
    }
}

impl<'a> Values<'a> {
    pub(super) fn of(entries: &'a [Entry<'a>]) -> Self {
        let port = Setting::of(entries, |it| it.port, |entry| !entry.is_folder());
        let password = Setting::of(entries, |it| it.password, |entry| !entry.is_folder());
        // A saved password belongs to the user of its folder, also if that is nobody.
        let needs_user = |entry: &Entry| !entry.is_folder() || entry.has_password;
        let user = Setting::of(entries, |it| it.user, needs_user);
        let command = Setting::of(entries, |it| it.command, |entry| entry.is_server());
        Self {
            entries,
            port,
            password,
            user: Texts::of(entries, user, |entry| entry.user),
            command: Texts::of(entries, command, |entry| entry.command),
        }
    }

    /// Does the port of this entry count, for itself or for somebody in it?
    pub(super) fn is_port_used(&self, number: usize) -> bool {
        self.port.is_own(number) && self.port.is_used[number]
    }

    pub(super) fn folder(&self, number: usize) -> Props {
        let has_password = self.entries[number].has_password || self.password.is_used[number];
        let asks = self.password.is_own(number) && has_password;
        Props {
            port: self.is_port_used(number).then(|| self.port_of(number)),
            user: self.user.own(number),
            password: asks.then_some(SecretSource::Ask),
            login_command: self.command.own(number),
            ..Props::default()
        }
    }

    /// Of a server or a foreign connection.
    pub(super) fn connection(&self, number: usize) -> (Props, ExpectedLogin) {
        let password_from = self.password.from[number];
        let password = if !self.entries[password_from].has_password {
            ExpectedPassword::Ask
        } else if password_from == number {
            ExpectedPassword::Own
        } else {
            ExpectedPassword::Folder(self.entries[password_from].origin.clone())
        };
        let own = Props {
            port: (self.port.is_own(number) && !self.entries[number].needs_no_port())
                .then(|| self.port_of(number)),
            user: self.user.own(number),
            password: (password_from == number).then_some(SecretSource::Ask),
            // Nothing is ever sent to a foreign connection.
            login_command: self
                .command
                .own(number)
                .filter(|_| self.entries[number].is_server()),
            ..Props::default()
        };
        let user = match self.user.value(number) {
            // A password must not go out under a name that a folder gets later.
            None if own.user.is_none() && password == ExpectedPassword::Ask => Expect::FromFolder,
            user => Expect::Exactly(user),
        };
        let expects = ExpectedLogin {
            port: Expect::Exactly(self.port_of(number)),
            user,
            command: self
                .command
                .value(number)
                .filter(|_| self.entries[number].is_server()),
            password,
        };
        (own, expects)
    }

    fn port_of(&self, number: usize) -> u16 {
        let from = self.port.from[number];
        if self.entries[from].needs_no_port() {
            return self.port_above(from);
        }
        self.entries[from].port.unwrap_or(SSH_PORT)
    }

    /// What the tree gives to a node that has no port and does not say so.
    fn port_above(&self, number: usize) -> u16 {
        let above = |&number: &usize| self.entries[number].parent;
        let mut folders = std::iter::successors(above(&number), above);
        let folder = folders.find(|&folder| self.is_port_used(folder));
        folder.map_or(SSH_PORT, |folder| self.port_of(folder))
    }
}
