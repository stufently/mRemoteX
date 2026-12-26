//! The shells of this computer, for the menu "+" and for the tabs that need one. Programs
//! come only from this list, never from a file.

use std::pin::Pin;
use std::rc::Rc;

use gpui_kit::AppContext as _;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::{App, Context, Entity, EventEmitter, Task, Window};
use mrx_local::{LocalShell, ThisComputer, installed_shells};

use crate::strings;

/// It can take seconds and runs in the background.
pub type Search = Pin<Box<dyn Future<Output = Vec<LocalShell>> + Send>>;
/// Begins a search.
pub type Find = Rc<dyn Fn() -> Search>;

/// Asks this computer.
pub fn search() -> Search {
    Box::pin(async { installed_shells(&ThisComputer) })
}

pub struct LocalShells {
    find: Find,
    /// What the last search has found.
    shells: Vec<LocalShell>,
    search: Option<Task<()>>,
}

/// A search is over.
pub struct Found;

impl EventEmitter<Found> for LocalShells {}

impl LocalShells {
    pub fn new(find: Find, cx: &mut Context<Self>) -> Self {
        let mut shells = Self {
            find,
            shells: Vec::new(),
            search: None,
        };
        shells.look(cx);
        shells
    }

    /// Does nothing while a search runs.
    pub fn look(&mut self, cx: &mut Context<Self>) {
        if self.search.is_some() {
            return;
        }
        let search = cx.background_spawn((self.find)());
        self.search = Some(cx.spawn(async move |this, cx| {
            let shells = search.await;
            let _ = this.update(cx, |this, cx| {
                this.shells = shells;
                this.search = None;
                cx.emit(Found);
                cx.notify();
            });
        }));
    }

    pub fn get(&self, id: &str) -> Option<&LocalShell> {
        self.shells.iter().find(|shell| shell.id == id)
    }

    fn items(&self, menu: PopupMenu, choose: &Rc<Choose>) -> PopupMenu {
        if self.shells.is_empty() {
            let why = match self.search {
                Some(_) => strings::LOOKING_FOR_SHELLS,
                None => strings::NO_SHELLS,
            };
            return menu.item(PopupMenuItem::new(why).disabled(true));
        }
        self.shells.iter().fold(menu, |menu, shell| {
            let (id, choose) = (shell.id.clone(), choose.clone());
            let item = PopupMenuItem::new(strings::shell_name(shell));
            menu.item(item.on_click(move |_, window, cx| choose(&id, window, cx)))
        })
    }
}

/// Gets the id of a shell.
pub type Choose = dyn Fn(&str, &mut Window, &mut App);

/// Fills a menu, and once more when a search ends while it is open.
pub fn fill(
    menu: PopupMenu,
    shells: &Entity<LocalShells>,
    choose: Rc<Choose>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let again = choose.clone();
    cx.observe_in(shells, window, move |menu, shells, window, cx| {
        menu.rebuild(window, cx, |menu, _, cx| {
            shells.read(cx).items(menu, &again)
        });
    })
    .detach();
    shells.read(cx).items(menu, &choose)
}
