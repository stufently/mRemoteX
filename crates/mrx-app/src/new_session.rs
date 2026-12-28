//! The window for a new session of tmux. It only asks: the tab creates the session.

mod filled;
mod view;

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, KeyBinding, NoAction, SharedString, Subscription, Window, px,
};
use mrx_core::Agent;
use mrx_tmux::create::{BadName, CreateProblem, check_name};

use crate::double_click::Typing;
use crate::strings;
pub use filled::Filled;

const KEY_CONTEXT: &str = "NewSession";

/// Call it once, after `gpui_kit::init`.
pub fn init(cx: &mut App) {
    // A field does not tell a press from a key that is held, so `with_enter` takes the key.
    let field = Some("NewSession > Input");
    cx.bind_keys([KeyBinding::new("enter", NoAction, field)]);
}

/// The server for the session.
pub struct Place {
    /// Safe to show.
    pub server: String,
    /// Of its last sessions, the last one first.
    pub folders: Vec<String>,
    /// tmux there ends with its last window.
    pub ends_unattached: bool,
}

/// None: the user wants no session.
type Then = Box<dyn FnOnce(Option<Filled>, &mut Window, &mut App)>;

struct NewSession {
    name: Entity<InputState>,
    folder: Entity<InputState>,
    run: Option<Agent>,
    problem: Option<SharedString>,
    folders: Rc<[String]>,
    ends_unattached: bool,
    typing: Rc<Typing>,
    then: Option<Then>,
    dialog: Rc<Cell<Option<DialogId>>>,
    _events: [Subscription; 2],
}

/// Opens the window. With `filled` it comes back by itself, and somebody can be typing.
pub fn open(
    place: Place,
    filled: Option<Filled>,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(Option<Filled>, &mut Window, &mut App) + 'static,
) {
    let dialog: Rc<Cell<Option<DialogId>>> = Rc::default();
    let opened = dialog.clone();
    let title = SharedString::from(strings::new_session_on(&place.server));
    let is_folder =
        matches!(&filled, Some(filled) if filled.problem == Some(CreateProblem::NoFolder));
    let form = cx.new(|cx| NewSession::new(place, filled, Box::new(then), dialog, window, cx));
    let first = match is_folder {
        true => form.read(cx).folder.clone(),
        false => form.read(cx).name.clone(),
    };
    let id = window.open_dialog(cx, move |this, _, _| {
        let closed = form.clone();
        this.width(px(480.))
            .title(title.clone())
            // What was typed must not go with a click next to the dialog.
            .overlay_closable(false)
            // Enter that nothing in the window takes asks the dialog to close.
            .on_ok(|_, _, _| false)
            .on_close(move |_, window, cx| {
                closed.update(cx, |form, cx| form.answer(None, window, cx));
            })
            .child(form.clone())
    });
    opened.set(Some(id));
    first.update(cx, |field, cx| field.focus(window, cx));
}

impl NewSession {
    fn new(
        place: Place,
        filled: Option<Filled>,
        then: Then,
        dialog: Rc<Cell<Option<DialogId>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let typing = match filled {
            Some(_) => Typing::watch(cx),
            None => Typing::expected(),
        };
        let filled = filled.unwrap_or_default();
        let mut field = |text: String, hint: &'static str| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(text)
                    .placeholder(hint)
            })
        };
        let fields = [
            field(filled.name, ""),
            field(filled.folder, strings::HOME_FOLDER),
        ];
        let events = fields.each_ref().map(|field| {
            cx.subscribe(field, |form, _, event, cx| {
                if let InputEvent::Change = event {
                    form.changed(cx);
                }
            })
        });
        let [name, folder] = fields;
        let problem = filled.problem.as_ref().map(strings::creation_problem);
        Self {
            name,
            folder,
            run: filled.run,
            problem: problem.map(Into::into),
            folders: place.folders.into(),
            ends_unattached: place.ends_unattached,
            typing,
            then: Some(then),
            dialog,
            _events: events,
        }
    }

    fn typed_name(&self, cx: &App) -> String {
        self.name.read(cx).text().to_string().trim().to_owned()
    }

    /// Tells of a name that tmux would refuse or change.
    fn changed(&mut self, cx: &mut Context<Self>) {
        self.problem = match check_name(&self.typed_name(cx)) {
            Ok(()) | Err(BadName::Empty) => None,
            Err(bad) => Some(strings::bad_name(bad).into()),
        };
        cx.notify();
    }

    fn choose_folder(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.folder.update(cx, |folder, cx| {
            folder.set_value(path.to_owned(), window, cx);
            folder.focus(window, cx);
        });
        self.changed(cx);
    }

    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The Enter that has opened the window can still be held, or was meant for a terminal.
        if self.typing.is_too_fresh() {
            return;
        }
        let name = self.typed_name(cx);
        if let Err(bad) = check_name(&name) {
            self.problem = Some(strings::bad_name(bad).into());
            self.name.update(cx, |name, cx| name.focus(window, cx));
            return cx.notify();
        }
        let filled = Filled {
            name,
            folder: self.folder.read(cx).text().to_string(),
            run: self.run,
            problem: None,
        };
        self.close(Some(filled), window, cx);
    }

    fn close(&mut self, filled: Option<Filled>, window: &mut Window, cx: &mut Context<Self>) {
        self.answer(filled, window, cx);
        if let Some(dialog) = self.dialog.take() {
            window.close_dialog_by_id(dialog, cx);
        }
    }

    /// Once: closing the dialog comes here again.
    fn answer(&mut self, filled: Option<Filled>, window: &Window, cx: &mut Context<Self>) {
        if let Some(then) = self.then.take() {
            window.defer(cx, move |window, cx| then(filled, window, cx));
        }
    }
}
