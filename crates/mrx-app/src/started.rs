//! The connections that this thread has begun, for the tests. Whether one comes to a server is for
//! the tests of `mrx-ssh`; here only counts that the program wants it, and that is known at once.

use std::cell::RefCell;

thread_local! {
    static PORTS: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
}

pub fn note(port: u16) {
    PORTS.with_borrow_mut(|ports| ports.push(port));
}

/// Takes one connection to the port away, if there is one.
pub fn take(port: u16) -> bool {
    PORTS.with_borrow_mut(|ports| {
        let found = ports.iter().position(|&other| other == port);
        found.map(|index| ports.remove(index)).is_some()
    })
}
