//! A scrollbar that is always seen. The usual one follows Windows, which hides it until the pointer
//! is over the list: nobody would know that there is more.

use std::rc::Rc;

use gpui_kit::component::scroll::{Scrollbar, ScrollbarAxis, ScrollbarHandle, ScrollbarMode};
use gpui_kit::prelude::*;
use gpui_kit::{Styled, div};

/// `parent` is around the list and has a place of its own, as for `vertical_scrollbar`.
#[track_caller]
pub fn always<E, H>(parent: E, list: &H) -> E
where
    E: InteractiveElement + ParentElement + Styled,
    H: ScrollbarHandle + Clone,
{
    let bar = Scrollbar::vertical(list)
        .mode(ScrollbarMode::Always)
        .viewport_from_layout();
    // What gets the keyboard comes into view, as with the usual one.
    Scrollbar::bind_scroll_parent(parent, Rc::new(list.clone()), ScrollbarAxis::Vertical)
        .child(div().absolute().inset_0().child(bar))
}
