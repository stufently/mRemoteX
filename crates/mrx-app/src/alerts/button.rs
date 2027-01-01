//! The number that the taskbar button should have, and how it got there.

#[cfg(any(windows, test))]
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

/// A call waits for the taskbar, which is another process, and meanwhile this thread can get messages
/// and run the next task. That one only leaves its number here: the call that has begun brings it
/// after its own, so an older number never comes last.
#[cfg(any(windows, test))]
#[derive(Default)]
pub struct Button {
    wanted: Cell<usize>,
    /// How often somebody has wanted a number, and how many of that are carried out.
    wishes: Cell<u32>,
    carried_out: Cell<u32>,
    is_busy: Cell<bool>,
    last: Cell<Told>,
}

#[cfg(any(windows, test))]
impl Button {
    pub fn want(&self, count: usize) {
        self.wanted.set(count);
        self.wishes.set(self.wishes.get() + 1);
    }

    pub fn carry_out(&self, show: &dyn Fn(usize) -> Outcome) {
        if self.is_busy.replace(true) {
            return;
        }
        while self.carried_out.get() != self.wishes.get() {
            self.carried_out.set(self.wishes.get());
            let count = self.wanted.get();
            let outcome = show(count);
            let calls = self.last.get().calls + 1;
            self.last.set(Told {
                count,
                outcome,
                calls,
            });
        }
        self.is_busy.set(false);
    }

    pub fn last(&self) -> Told {
        self.last.get()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// The taskbar has what has come there last.
    #[test]
    fn a_new_number_during_a_call_comes_last() {
        fn show(button: &Button, taskbar: &RefCell<Vec<usize>>, count: usize) -> Outcome {
            if count == 1 {
                // Two agents more, each with a task of its own.
                for more in [2, 3] {
                    button.want(more);
                    button.carry_out(&|count| show(button, taskbar, count));
                }
            }
            taskbar.borrow_mut().push(count);
            Outcome::Shown
        }
        let (button, taskbar) = (Button::default(), RefCell::default());
        button.want(1);
        button.carry_out(&|count| show(&button, &taskbar, count));
        assert_eq!(taskbar.borrow().last(), Some(&3), "{taskbar:?}");
        assert_eq!(button.last().count, 3);
    }

    #[test]
    fn each_wish_is_carried_out_once() {
        let (button, calls) = (Button::default(), RefCell::new(Vec::new()));
        let show = |count| {
            calls.borrow_mut().push(count);
            Outcome::Failed(-1)
        };
        // Both tasks run after the second wish.
        button.want(1);
        button.want(2);
        button.carry_out(&show);
        button.carry_out(&show);
        // The same number for a new button.
        button.want(2);
        button.carry_out(&show);
        assert_eq!(*calls.borrow(), [2, 2]);
        let last = Told {
            count: 2,
            outcome: Outcome::Failed(-1),
            calls: 2,
        };
        assert_eq!(button.last(), last);
    }
}
