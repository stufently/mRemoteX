//! From what was typed or clicked to a change of the document.

use std::rc::Rc;

use gpui_kit::{App, Context, SharedString, Window};
use mrx_core::{AuthKind, Command, Document, NodeId, SecretKind};

use super::closing::tell_not_done;
use super::fields::{Change, Field, put_first};
use super::{Properties, PropertiesRequest, TextField, Then};
use crate::changes::{self, Make, Outcome};
use crate::strings;

impl Properties {
    /// The change that the text of the field stands for. None: nobody has typed anything.
    pub(super) fn typed(&self, field: Field, cx: &App) -> Option<Result<Make, &'static str>> {
        let id = self.node?;
        let TextField {
            input,
            filled,
            opened,
            ..
        } = self.text(field);
        let text = input.read(cx).text().to_string();
        if text == *filled && !opened {
            return None;
        }
        let node = self.workspace.read(cx).document.tree.get(id);
        let keys = node.and_then(|node| node.own.key_files.as_deref());
        let change = field.parse(&text, keys.unwrap_or_default());
        Some(change.map(|change| make(id, change)))
    }

    /// The user has left the field or pressed Enter.
    pub(super) fn commit(&mut self, field: Field, window: &mut Window, cx: &mut Context<Self>) {
        // The question takes the focus from the field too.
        if self.is_busy() {
            return;
        }
        match self.typed(field, cx) {
            // Perhaps somebody has typed the former text again.
            None => {
                self.texts[field as usize].problem = None;
                cx.notify();
            }
            Some(Ok(make)) => self.change(make, Some(field), None, window, cx),
            Some(Err(problem)) => self.show_problem(field, problem.into(), cx),
        }
    }

    pub(super) fn show_problem(
        &mut self,
        field: Field,
        problem: SharedString,
        cx: &mut Context<Self>,
    ) {
        self.texts[field as usize].problem = Some(problem);
        // A change can also fail after they have been hidden.
        cx.emit(PropertiesRequest::Show);
        cx.notify();
    }

    /// Carries out what was typed. `place` and `then` are those of `run`. The passphrase goes
    /// with the first key, so the user is asked.
    pub(super) fn change(
        &mut self,
        make: Make,
        place: Option<Field>,
        then: Option<Then>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.drops_passphrase(&make, cx) {
            self.ask_to_remove(SecretKind::Passphrase, make, place, then, window, cx);
        } else {
            self.run(make, place, then, window, cx);
        }
    }

    /// `field`: where to show that it has failed. Its text stays then.
    pub(super) fn run(
        &mut self,
        make: Make,
        field: Option<Field>,
        then: Option<Then>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let change = self.begin();
        let this = cx.entity();
        changes::run(
            &self.workspace,
            make,
            window,
            cx,
            move |outcome, window, cx| {
                drop(change);
                let is_done = matches!(outcome, Outcome::Done(_));
                // The window was to close.
                if let (Outcome::Failed(error), Some(field), Some(_)) = (&outcome, field, &then) {
                    let problem = strings::command_failed(error);
                    tell_not_done(field, &problem, window, cx);
                }
                this.update(cx, |this, cx| {
                    match (outcome, field) {
                        (Outcome::Failed(error), Some(field)) => {
                            this.show_problem(field, strings::command_failed(&error).into(), cx);
                        }
                        (outcome, None) => changes::tell_failure(outcome, window, cx),
                        (_, Some(field)) => this.reset(field, window, cx),
                    }
                    cx.notify();
                });
                if let Some(then) = then.filter(|_| is_done) {
                    then(window, cx);
                }
            },
        );
    }

    /// "Own": begins with the value that counts now.
    pub(super) fn open(&mut self, field: Field, window: &mut Window, cx: &mut Context<Self>) {
        let tree = &self.workspace.read(cx).document.tree;
        let found = self.node.and_then(|id| tree.get(id).zip(tree.resolve(id)));
        let Some((node, settings)) = found else {
            return;
        };
        let (value, _) = field.value(node, &settings);
        self.fill(field, value, true, window, cx);
        self.text(field).input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
    }

    /// "Inherit". Of the keys all go, not only the first one.
    pub(super) fn inherit(&mut self, field: Field, window: &mut Window, cx: &mut Context<Self>) {
        self.reset(field, window, cx);
        let tree = &self.workspace.read(cx).document.tree;
        let node = self.node.and_then(|id| tree.get(id));
        if node.is_some_and(|node| field.own_text(node).is_some())
            && let (Some(id), Ok(change)) = (self.node, field.parse("", &[]))
        {
            self.change(make(id, change), Some(field), None, window, cx);
        }
    }

    /// Changes something without a text.
    pub(super) fn set(&mut self, change: Change, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.node {
            self.run(make(id, change), None, None, window, cx);
        }
    }
}

pub(super) fn make(id: NodeId, change: Change) -> Make {
    Rc::new(move |document: &Document| {
        let node = document.tree.get(id)?;
        Some(match &change {
            Change::Name(name) => Command::Rename {
                id,
                name: name.clone(),
            },
            Change::Host(host) => Command::SetHost {
                id,
                host: host.clone(),
            },
            Change::Description(text) => Command::SetDescription {
                id,
                text: text.clone(),
            },
            Change::Key(path) => {
                let mut props = node.own.clone();
                put_first(&mut props, path);
                // A key that nothing logs in with is of no use. One that is inherited stays so.
                if document.tree.resolve(id)?.auth.value == AuthKind::Password {
                    props.auth = Some(AuthKind::KeyFile);
                }
                Command::SetProps { id, props }
            }
            Change::Own(change) => {
                let mut props = node.own.clone();
                change(&mut props);
                Command::SetProps { id, props }
            }
        })
    })
}
