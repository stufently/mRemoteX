use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_kit::TestAppContext;

use super::{Attempt, TestClipboard};

/// A clipboard that another program can hold.
#[derive(Clone, Default)]
pub struct HeldClipboard {
    pub held: Rc<Cell<bool>>,
    pub changed: Rc<Cell<bool>>,
    /// Everything that was copied.
    pub copied: Rc<RefCell<Vec<String>>>,
}

impl HeldClipboard {
    pub fn install(cx: &mut TestAppContext) -> Self {
        let clipboard = Self::default();
        clipboard.held.set(true);
        let used = clipboard.clone();
        TestClipboard::install(
            move |text| {
                if used.held.get() {
                    return Attempt::Busy;
                }
                if used.changed.get() {
                    return Attempt::Changed;
                }
                used.copied.borrow_mut().push(text.to_owned());
                Attempt::Done
            },
            cx,
        );
        clipboard
    }
}
