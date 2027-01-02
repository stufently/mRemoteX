//! What was typed when the window closes, a connection begins or another node is shown.

use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Context, Window};

use super::fields::Field;
use super::{Properties, Then};
use crate::readable;
use crate::strings;
use crate::visible::visible_text;

impl Properties {
    pub(super) fn is_busy(&self) -> bool {
        self.busy.strong_count() > 0
    }

    /// Until the result is dropped. A question that is gone without an answer drops it too.
    pub(super) fn begin(&mut self) -> Rc<()> {
        let change = Rc::new(());
        self.busy = Rc::downgrade(&change);
        change
    }

    /// Writes one text that nobody has written yet. `false`: nothing was typed. After `true`,
    /// `then` is called only if the change was made. Otherwise the text stays, and the user sees
    /// why.
    pub fn finish(&mut self, then: Then, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.is_busy() {
            // Perhaps with a question.
            return true;
        }
        // The password comes last: it must not be saved for the former address.
        for field in Field::ALL {
            match self.typed(field, cx) {
                None => {}
                Some(Ok(make)) => {
                    self.change(make, Some(field), Some(then), window, cx);
                    return true;
                }
                Some(Err(problem)) => {
                    self.show_problem(field, problem.into(), cx);
                    tell_not_done(field, problem, window, cx);
                    return true;
                }
            }
        }
        let typed = self.typing;
        let make = typed.and_then(|kind| self.take_typed(kind, window, cx));
        let is_typed = make.is_some();
        if let Some(make) = make {
            self.run(make, None, Some(then), window, cx);
        }
        is_typed
    }

    /// Whether a text makes no sense. It stays, and the user sees why.
    pub fn refuses(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        for field in Field::ALL {
            if let Some(Err(problem)) = self.typed(field, cx) {
                self.show_problem(field, problem.into(), cx);
                tell_not_done(field, problem, window, cx);
                return true;
            }
        }
        false
    }

    /// The fields are about to go from the screen: writes what was typed, as if the user had left
    /// them. That can open a question at once, which takes the keyboard.
    pub fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(kind) = self.typing {
            self.save_typed(kind, window, cx);
        }
        for field in Field::ALL {
            self.commit(field, window, cx);
        }
    }

    /// The fields are about to belong to another node. A text that makes no sense is dropped.
    pub(super) fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Then the text that is right is being written.
        let is_busy = self.is_busy();
        if let Some(kind) = self.typing {
            self.save_typed(kind, window, cx);
        }
        for field in Field::ALL {
            match self.typed(field, cx) {
                None => {}
                Some(Ok(_)) if is_busy => {}
                Some(Ok(make)) => self.change(make, None, None, window, cx),
                Some(Err(problem)) => self.tell_dropped(field, problem, window, cx),
            }
        }
    }

    fn tell_dropped(&self, field: Field, problem: &str, window: &mut Window, cx: &mut App) {
        let tree = &self.workspace.read(cx).document.tree;
        // It can have been deleted.
        if let Some(node) = self.node.and_then(|id| tree.get(id)) {
            let text =
                strings::field_not_changed(&visible_text(&node.name), field.label(), problem);
            window.push_notification(readable::error(text), cx);
        }
    }
}

/// Every try to close the window or to connect replaces the last message.
struct NotDone;

/// The field with the error can be out of sight.
pub(super) fn tell_not_done(field: Field, problem: &str, window: &mut Window, cx: &mut App) {
    let text = strings::of_field(field.label(), problem);
    let notice = readable::error(text).id::<NotDone>();
    window.push_notification(notice, cx);
}
