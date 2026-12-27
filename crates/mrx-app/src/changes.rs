//! Changes that a person makes in the window. One that gives a saved password or a key to
//! another login needs an answer first.

use std::collections::BTreeSet;
use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Entity, Window};
use mrx_core::{Command, CommandError, Document, LoginChange, NodeId, NodeKind, Tree};

use crate::question::{self, Question};
use crate::readable;
use crate::strings;
use crate::visible::visible_text;
use crate::workspace::Workspace;

/// The open questions about changes, for the window that is to close under one.
#[derive(Default)]
pub struct Questions(Rc<()>);

/// The question counts as open until this is dropped.
pub struct QuestionGuard {
    _open: Rc<()>,
}

impl Questions {
    /// Each question keeps a copy, which goes with it, however that happens.
    pub fn is_any_open(&self) -> bool {
        Rc::strong_count(&self.0) > 1
    }

    /// Also for a window in which the user has begun something.
    pub fn hold(&self) -> QuestionGuard {
        QuestionGuard {
            _open: self.0.clone(),
        }
    }
}

/// Makes the command for the document as it is at that moment. None: there is nothing to
/// change any more.
pub type Make = Rc<dyn Fn(&Document) -> Option<Command>>;

pub enum Outcome {
    /// With the node that was created.
    Done(Option<NodeId>),
    /// The user does not want it. Nothing has changed.
    Refused,
    /// Nothing has changed.
    Failed(CommandError),
}

type Then = Box<dyn FnOnce(Outcome, &mut Window, &mut App)>;

/// Carries the command out after the current event, so that `then` can use the view that has
/// called this.
pub fn run(
    workspace: &Entity<Workspace>,
    make: Make,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(Outcome, &mut Window, &mut App) + 'static,
) {
    let workspace = workspace.clone();
    window.defer(cx, move |window, cx| {
        go_on(workspace, make, BTreeSet::new(), Box::new(then), window, cx);
    });
}

/// Asks before a change. Until the question has gone, the window does not close: the change would
/// be lost without a word.
pub fn ask(
    workspace: &Entity<Workspace>,
    question: Question,
    window: &mut Window,
    cx: &mut App,
    answer: impl FnOnce(bool, &mut Window, &mut App) + 'static,
) {
    let open = workspace.read(cx).questions.hold();
    question::ask(question, window, cx, move |yes, window, cx| {
        // The answer can go on with closing the window.
        drop(open);
        answer(yes, window, cx);
    });
}

/// `agreed`: the servers that the user has seen in a question.
fn go_on(
    workspace: Entity<Workspace>,
    make: Make,
    agreed: BTreeSet<NodeId>,
    then: Then,
    window: &mut Window,
    cx: &mut App,
) {
    let result = workspace.update(cx, |workspace, cx| {
        let made =
            |workspace: &Workspace| make(&workspace.document).ok_or(CommandError::NoSuchNode);
        let command = made(workspace)?;
        match workspace.run(command, LoginChange::Refuse, cx) {
            Err(CommandError::LoginChanges(servers))
                if servers.iter().all(|server| agreed.contains(server)) =>
            {
                let command = made(workspace)?;
                workspace.run(command, LoginChange::Allow, cx)
            }
            result => result,
        }
    });
    let servers = match result {
        Ok(created) => return then(Outcome::Done(created), window, cx),
        Err(CommandError::LoginChanges(servers)) => servers,
        Err(error) => return then(Outcome::Failed(error), window, cx),
    };
    let tree = &workspace.read(cx).document.tree;
    let names = servers.iter().filter_map(|&id| server_name(tree, id));
    let question = Question {
        title: strings::LOGIN_CHANGES.into(),
        text: vec![strings::LOGIN_CHANGES_TEXT.into()],
        names: strings::some_of(names.collect()),
        agree: ("login-agree", strings::CHANGE),
    };
    let asked = workspace.clone();
    ask(
        &asked,
        question,
        window,
        cx,
        move |yes, window, cx| match yes {
            true => {
                let agreed = servers.into_iter().collect();
                go_on(workspace, make, agreed, then, window, cx);
            }
            false => then(Outcome::Refused, window, cx),
        },
    );
}

/// For a change that shows nothing of its own.
pub fn tell_failure(outcome: Outcome, window: &mut Window, cx: &mut App) {
    if let Outcome::Failed(error) = outcome {
        window.push_notification(readable::error(strings::command_failed(&error)), cx);
    }
}

fn server_name(tree: &Tree, id: NodeId) -> Option<String> {
    let node = tree.get(id)?;
    let name = visible_text(&node.name);
    Some(match &node.kind {
        NodeKind::Server { host, .. } if *host != node.name => {
            format!("{name} ({})", visible_text(host))
        }
        _ => name,
    })
}
