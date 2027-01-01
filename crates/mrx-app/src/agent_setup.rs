//! The window that sets up the status of agents on a server. It shows first what would change, and
//! nothing is written before its button. The settings of the person are here only while the window is
//! open, and nothing of them gets to the screen: only our own lines and the paths.

mod asking;
mod changes;
mod choosing;
mod folder;
mod head;
mod outcome;
mod page;
mod room;
mod row;
mod shown;
mod view;

use std::collections::BTreeSet;
use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, FocusHandle, ScrollHandle, SharedString, Task, Window, px};
use mrx_agent_setup::Goal;
use mrx_agent_setup::find::Place;
use mrx_core::{Account, Agent, NodeId};

use crate::changes::QuestionGuard;
use crate::double_click::Typing;
use crate::lines::Lines;
use crate::strings;
use crate::tmux::Sessions;
use crate::visible::short_text;
use crate::workspace::Workspace;
use outcome::{Outcome, Sent};
use row::RowText;
use shown::{Key, Shown};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Busy {
    Looking,
    Writing,
}

pub struct AgentSetup {
    server: NodeId,
    /// The scripts are for this login only.
    account: Account,
    sessions: Entity<Sessions>,
    workspace: Entity<Workspace>,
    goal: Goal,
    /// None: nothing was found yet, or it is out of date.
    shown: Option<Shown>,
    /// What the person has left out, while nothing is shown.
    left_out: BTreeSet<Key>,
    /// The same for the screen.
    rows: Vec<RowText>,
    changes: Lines,
    /// How many files the button changes.
    files: usize,
    /// Folders that the person has named.
    typed: Vec<Place>,
    /// The last of them, until it is found.
    named: Option<Place>,
    folder: Entity<InputState>,
    folder_agent: Agent,
    folder_problem: Option<&'static str>,
    busy: Option<Busy>,
    /// A change whose end nobody has seen in the files yet.
    sent: Option<Sent>,
    outcomes: Vec<Outcome>,
    problem: Option<SharedString>,
    typing: Rc<Typing>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    dialog: Option<DialogId>,
    /// The program does not close in the middle of a change.
    guard: Option<QuestionGuard>,
    task: Option<Task<()>>,
}

#[cfg(test)]
thread_local! {
    static LAST: std::cell::RefCell<Option<gpui_kit::WeakEntity<AgentSetup>>> =
        const { std::cell::RefCell::new(None) };
}

/// The window that was opened last.
#[cfg(test)]
pub fn last() -> gpui_kit::WeakEntity<AgentSetup> {
    LAST.with_borrow(|last| last.clone().expect("no window"))
}

/// Shows the window and begins to look. `name` is safe to show.
pub fn open(
    server: NodeId,
    name: &str,
    sessions: &Entity<Sessions>,
    workspace: &Entity<Workspace>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(account) = sessions.read(cx).account(server).cloned() else {
        return;
    };
    let view = cx.new(|cx| {
        let hint = strings::FOLDER_HINT;
        AgentSetup {
            server,
            account,
            sessions: sessions.clone(),
            workspace: workspace.clone(),
            goal: Goal::SetUp,
            shown: None,
            left_out: BTreeSet::new(),
            rows: Vec::new(),
            changes: Lines::new("setup-changes", strings::SETUP_CHANGES, cx),
            files: 0,
            typed: Vec::new(),
            named: None,
            folder: cx.new(|cx| InputState::new(window, cx).placeholder(hint)),
            folder_agent: Agent::Claude,
            folder_problem: None,
            busy: None,
            sent: None,
            outcomes: Vec::new(),
            problem: None,
            typing: Typing::watch(window, cx),
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            dialog: None,
            guard: None,
            task: None,
        }
    });
    #[cfg(test)]
    LAST.set(Some(view.downgrade()));
    let title = SharedString::from(strings::agent_status_on(&short_text(name)));
    let shown = view.clone();
    let dialog = window.open_dialog(cx, move |dialog, _, cx| {
        let is_writing = shown.read(cx).busy == Some(Busy::Writing);
        let (closed, shown) = (shown.clone(), shown.clone());
        dialog
            .title(title.clone())
            .width(px(680.))
            .overlay_closable(false)
            .close_button(!is_writing)
            // Enter that nothing in the window takes.
            .on_ok(|_, _, _| false)
            .on_cancel(move |_, _, _| !is_writing)
            .on_close(move |_, _, cx| closed.update(cx, |this, _| this.clear()))
            // Not as a child: those scroll all together, and here only the lists are to.
            .content(move |content, _, _| content.min_h_0().child(shown.clone()))
    });
    view.update(cx, |this, cx| {
        this.dialog = Some(dialog);
        // No button has the keyboard at first.
        this.focus.focus(window, cx);
        this.look(window, cx);
    });
}

impl AgentSetup {
    /// Forgets everything that has come from the server. The dialog can still fade away.
    fn clear(&mut self) {
        self.typing.stop();
        (self.task, self.busy, self.dialog) = (None, None, None);
        (self.shown, self.sent, self.guard) = (None, None, None);
        self.left_out.clear();
        self.rows.clear();
        self.outcomes.clear();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A button that looks disabled can still have the keyboard.
        if self.busy == Some(Busy::Writing) {
            return;
        }
        if let Some(dialog) = self.dialog {
            self.clear();
            window.close_dialog_by_id(dialog, cx);
        }
    }

    /// Nothing of the server is left.
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.shown.is_none()
            && self.left_out.is_empty()
            && self.sent.is_none()
            && self.task.is_none()
    }
}
