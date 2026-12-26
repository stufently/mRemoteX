//! What was typed when the window closes or shows another node.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::{App, Context, SharedString, Window};

use super::fields::Field;
use super::{Properties, Then};

impl Properties {
    /// Writes one text that nobody has written yet. A text that makes no sense is dropped, or
    /// with `then` it stays and the user sees why.
    pub(super) fn write_next(
        &mut self,
        then: Option<Then>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.busy {
            // Perhaps with a question. A window that is to close stays for it.
            return then.is_some();
        }
        if let Some(kind) = self.typing
            && let Some(make) = self.take_typed(kind, window, cx)
        {
            self.run(make, None, then, window, cx);
            return true;
        }
        for field in Field::ALL {
            // Without `then` the fields are about to belong to another node.
            let place = then.is_some().then_some(field);
            match self.typed(field, cx) {
                None => {}
                Some(Ok(make)) => {
                    self.change(field, make, place, then, window, cx);
                    return true;
                }
                Some(Err(problem)) if then.is_some() => {
                    self.show_problem(field, problem.into(), cx);
                    tell_at_closing(problem.into(), window, cx);
                    return true;
                }
                Some(Err(_)) => {}
            }
        }
        false
    }
}

/// Every try to close the window replaces the last message.
struct NotClosed;

/// The field with the error can be out of sight.
pub(super) fn tell_at_closing(problem: SharedString, window: &mut Window, cx: &mut App) {
    let notice = Notification::error(problem).id::<NotClosed>();
    window.push_notification(notice, cx);
}
