//! The number that the taskbar button should have, and how it got there.

#[cfg(windows)]
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Outcome {
    #[default]
    NeverAsked,
    Shown,
    /// The window has no handle of Windows.
    NoWindow,
    /// With this code of Windows.
    Failed(i32),
}

/// The last call, for the report.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Told {
    pub count: usize,
    pub outcome: Outcome,
    /// All until now.
    pub calls: u32,
}

#[cfg(windows)]
#[derive(Default)]
pub struct Button {
    wanted: Cell<usize>,
    last: Cell<Told>,
}

#[cfg(windows)]
impl Button {
    pub fn want(&self, count: usize) {
        self.wanted.set(count);
    }

    pub fn carry_out(&self, show: &dyn Fn(usize) -> Outcome) {
        let count = self.wanted.get();
        let outcome = show(count);
        let calls = self.last.get().calls + 1;
        self.last.set(Told {
            count,
            outcome,
            calls,
        });
    }

    pub fn last(&self) -> Told {
        self.last.get()
    }
}
