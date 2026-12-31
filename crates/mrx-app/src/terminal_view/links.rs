//! Web links: Ctrl shows the one under the pointer, a click with it opens it.
//!
//! The server can change the text at any moment. So only that is opened which a person could see in
//! the last frame, underlined and in the status bar, and which is still there at the release.

use std::rc::Rc;
use std::sync::atomic::Ordering;

use gpui_kit::{
    Context, Modifiers, ModifiersChangedEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Window,
};
use mrx_term::{Link, TerminalModel, WebAddress};

use super::TerminalView;
use super::place::Place;
use crate::open_address::{ask_first, open_address};

#[derive(Default)]
pub(super) struct Links {
    /// The pointer is there, and no button is held for something else.
    over: Option<Place>,
    /// Ctrl is held, and nothing else.
    is_wanted: bool,
    /// Of the copy of the model that is drawn next.
    current: Option<Rc<Link>>,
    /// Of the last frame.
    drawn: Option<Rc<Link>>,
    /// The left button went down on it.
    pressed: Option<Rc<Link>>,
}

impl Links {
    fn place(&self) -> Option<Place> {
        self.over.filter(|_| self.is_wanted)
    }

    /// Until the pointer moves. A new size comes while the window is drawn, after its status bar.
    pub(super) fn leave(&mut self) {
        (self.over, self.pressed) = (None, None);
    }

    /// The model must be the same as the copy of it that is drawn next.
    pub(super) fn look(&mut self, model: &TerminalModel) {
        let place = self.place();
        let link = place.and_then(|place| model.link_at(place.row, place.col));
        self.current = link.map(Rc::new);
    }

    /// The cells to underline.
    pub(super) fn cells(&self) -> Option<Vec<(u16, u16, u16)>> {
        Some(self.current.as_ref()?.cells.clone())
    }

    /// This frame has it.
    pub(super) fn painted(&mut self) {
        self.drawn = self.current.clone();
    }

    /// What a person sees at this place now.
    fn seen(&self, place: Place) -> Option<&Rc<Link>> {
        let link = self.drawn.as_ref()?;
        let is_there = self.current == self.drawn && link.has_cell(place.row, place.col);
        is_there.then_some(link)
    }
}

/// AltGr is Ctrl and Alt, and Shift takes the mouse from a program.
fn is_wanted(modifiers: Modifiers) -> bool {
    modifiers.control && !modifiers.shift && !modifiers.alt && !modifiers.platform
}

impl TerminalView {
    /// For the status bar, while the link is underlined.
    pub fn link_address(&self) -> Option<&WebAddress> {
        Some(&self.links.current.as_ref()?.address)
    }

    pub(super) fn on_modifiers_changed(
        &mut self,
        event: &ModifiersChangedEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.point_at(self.links.over, is_wanted(event.modifiers), cx);
    }

    /// `hovered`: the pointer is over the terminal and nothing covers it.
    pub(super) fn look_for_link(
        &mut self,
        event: &MouseMoveEvent,
        hovered: bool,
        cx: &mut Context<Self>,
    ) {
        if event.pressed_button.is_none() {
            // The release went to another window.
            self.links.pressed = None;
        }
        let is_free = event.pressed_button.is_none() || self.links.pressed.is_some();
        let over = self.place_inside(event.position);
        let over = over.filter(|_| hovered && is_free);
        self.point_at(over, is_wanted(event.modifiers), cx);
    }

    pub(super) fn leave_link(&mut self, cx: &mut Context<Self>) {
        self.links.pressed = None;
        self.point_at(None, false, cx);
    }

    /// The link must be of the copy of the model that is on the screen. New output makes another copy in
    /// one of the next frames, and that looks here again.
    fn point_at(&mut self, over: Option<Place>, is_wanted: bool, cx: &mut Context<Self>) {
        let last = self.links.place();
        (self.links.over, self.links.is_wanted) = (over, is_wanted);
        let place = self.links.place();
        if last.map(Place::cell) == place.map(Place::cell) {
            return;
        }
        let had_link = self.links.current.is_some();
        let link = self.links.current.take();
        self.links.current =
            link.filter(|link| place.is_some_and(|place| link.has_cell(place.row, place.col)));
        if self.links.current.is_some() {
            return;
        }
        if place.is_some() {
            let model = self.shared.model.lock();
            // Under the lock: output sets it there.
            if !self.shared.dirty.load(Ordering::Acquire) {
                self.links.look(&model);
            }
        }
        if had_link || self.links.current.is_some() {
            cx.notify();
        }
    }

    /// Whether the press is for a link. Then nobody else gets it, nor the release.
    pub(super) fn press_link(&mut self, event: &MouseDownEvent) -> bool {
        self.links.pressed = None;
        if event.button != MouseButton::Left || !is_wanted(event.modifiers) {
            return false;
        }
        let place = self.place_inside(event.position);
        let Some(link) = place.and_then(|place| self.links.seen(place)).cloned() else {
            return false;
        };
        // The first click of a double click has opened it.
        self.links.pressed = (event.click_count == 1).then_some(link);
        true
    }

    pub(super) fn release_link(
        &mut self,
        event: &MouseUpEvent,
        hovered: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(link) = self.links.pressed.take() else {
            return;
        };
        let place = self.place_inside(event.position).filter(|_| hovered);
        let seen = place.and_then(|place| self.links.seen(place));
        if !is_wanted(event.modifiers) || seen != Some(&link) {
            return;
        }
        match link.doubt {
            None => open_address(&link.address, cx),
            Some(doubt) => {
                let address = link.address.clone();
                // The view is in use here, and the dialog has to look at the window.
                window.defer(cx, move |window, cx| ask_first(address, doubt, window, cx));
            }
        }
    }
}
