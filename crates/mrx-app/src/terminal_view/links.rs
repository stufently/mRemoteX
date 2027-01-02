//! Web links: Ctrl shows the one under the pointer, a click with it opens it, and one with Shift, too,
//! copies its address.
//!
//! The server can change the text at any moment. So a click is for the link that a person could see
//! in the last frame before it, underlined and in the status bar. Its text may move until the release,
//! as it does above the output of an agent, but another link in its place ends the click.

mod click;

use std::rc::Rc;
use std::sync::atomic::Ordering;

use gpui_kit::{
    Context, ModifiersChangedEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Window,
};
use mrx_term::{Link, TerminalModel, WebAddress};

use super::TerminalView;
use super::place::Place;
pub use click::LinkClick;

#[derive(Default)]
pub(super) struct Links {
    /// The pointer is there, and no button is held for something else.
    over: Option<Place>,
    /// By the keys that are held.
    click: Option<LinkClick>,
    /// Of the copy of the model that is drawn next.
    current: Option<Rc<Link>>,
    /// Of the last frame.
    drawn: Option<Rc<Link>>,
    /// The left button went down on it.
    pressed: Option<(Rc<Link>, LinkClick)>,
}

impl Links {
    fn place(&self) -> Option<Place> {
        self.over.filter(|_| self.click.is_some())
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

    /// Whether the release at this place ends a click on the link.
    fn is_clicked(&self, link: &Link, place: Place) -> bool {
        let now = self.current.as_ref();
        let now = now.filter(|now| now.has_cell(place.row, place.col));
        let is_same = |now: &Rc<Link>| (&now.address, now.doubt) == (&link.address, link.doubt);
        link.has_cell(place.row, place.col) && now.is_none_or(is_same)
    }
}

impl TerminalView {
    /// For the status bar, while the link is underlined.
    pub fn link_address(&self) -> Option<&WebAddress> {
        Some(&self.links.current.as_ref()?.address)
    }

    /// For the status bar, too.
    pub fn link_click(&self) -> Option<LinkClick> {
        self.links.click
    }

    pub(super) fn on_modifiers_changed(
        &mut self,
        event: &ModifiersChangedEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.point_at(self.links.over, LinkClick::with(event.modifiers), cx);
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
        self.point_at(over, LinkClick::with(event.modifiers), cx);
    }

    pub(super) fn leave_link(&mut self, cx: &mut Context<Self>) {
        self.links.pressed = None;
        self.point_at(None, None, cx);
    }

    /// The link must be of the copy of the model that is on the screen. New output makes another copy in
    /// one of the next frames, and that looks here again.
    fn point_at(&mut self, over: Option<Place>, click: Option<LinkClick>, cx: &mut Context<Self>) {
        let last = self.links.place();
        if self.links.click != click && self.links.current.is_some() {
            cx.notify();
        }
        (self.links.over, self.links.click) = (over, click);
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
        let click = LinkClick::with(event.modifiers).filter(|_| event.button == MouseButton::Left);
        let Some(click) = click else {
            return false;
        };
        let place = self.place_inside(event.position);
        let Some(link) = place.and_then(|place| self.links.seen(place)).cloned() else {
            return false;
        };
        // The first click of a double click has opened it.
        self.links.pressed = (event.click_count == 1).then_some((link, click));
        true
    }

    pub(super) fn release_link(
        &mut self,
        event: &MouseUpEvent,
        hovered: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((link, click)) = self.links.pressed.take() else {
            return;
        };
        let place = self.place_inside(event.position).filter(|_| hovered);
        let is_clicked = place.is_some_and(|place| self.links.is_clicked(&link, place));
        // A hand can let go of Shift first. Pressed later, it asks for something else.
        let is_held =
            [Some(click), Some(LinkClick::Open)].contains(&LinkClick::with(event.modifiers));
        if !is_held || !is_clicked {
            return;
        }
        click.run(&link, window, cx);
    }
}
