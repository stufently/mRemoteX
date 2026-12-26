//! From what was typed or clicked to a change of the document.

use std::rc::Rc;

use gpui_kit::{App, Context, Window};
use mrx_core::{Command, Document, NodeId, SecretKind};

use super::fields::{Change, Field};
use super::{Properties, TextField, Then};
use crate::changes::{self, Make, Outcome};
use crate::strings;

impl Properties {
    /// Writes one text that nobody has written yet. A text that makes no sense is dropped.
    pub(super) fn write_next(
        &mut self,
        then: Option<Then>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.busy {
            return false;
        }
        if let Some(kind) = self.typing
            && let Some(make) = self.take_typed(kind, window, cx)
        {
            self.run(make, None, then, window, cx);
            return true;
        }
        for field in Field::ALL {
            let make = self.typed(field, cx).and_then(Result::ok);
            // It would drop the passphrase, and nobody can be asked here.
            let make = make.filter(|_| field != Field::Key || !self.has_passphrase(cx));
            self.reset(field, window, cx);
            if let Some(make) = make {
                self.run(make, None, then, window, cx);
                return true;
            }
        }
        false
    }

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
        Some(field.parse(&text).map(|change| make(id, change)))
    }

    /// The user has left the field or pressed Enter.
    pub(super) fn commit(&mut self, field: Field, window: &mut Window, cx: &mut Context<Self>) {
        // The question takes the focus from the field too.
        if self.busy {
            return;
        }
        match self.typed(field, cx) {
            None => {}
            // The passphrase goes with the old key.
            Some(Ok(make)) if field == Field::Key && self.has_passphrase(cx) => {
                self.ask_to_remove(SecretKind::Passphrase, make, window, cx);
            }
            Some(Ok(make)) => self.run(make, Some(field), None, window, cx),
            Some(Err(problem)) => {
                self.problem = Some((field, problem.into()));
                cx.notify();
            }
        }
    }

    /// `field`: where to show that it has failed.
    pub(super) fn run(
        &mut self,
        make: Make,
        field: Option<Field>,
        then: Option<Then>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = true;
        let this = cx.entity();
        changes::run(
            &self.workspace,
            make,
            window,
            cx,
            move |outcome, window, cx| {
                let refused = matches!(outcome, Outcome::Refused);
                this.update(cx, |this, cx| {
                    this.busy = false;
                    this.problem = None;
                    match (outcome, field) {
                        (Outcome::Failed(error), Some(field)) => {
                            this.problem = Some((field, strings::command_failed(&error).into()));
                        }
                        (outcome, None) => changes::tell_failure(outcome, window, cx),
                        (_, Some(field)) => this.reset(field, window, cx),
                    }
                    cx.notify();
                });
                if let Some(then) = then {
                    then(!refused, window, cx);
                }
            },
        );
    }

    /// "Own": begins with the value that counts now.
    pub(super) fn open(&mut self, field: Field, window: &mut Window, cx: &mut Context<Self>) {
        let tree = &self.workspace.read(cx).document.tree;
        let Some(settings) = self.node.and_then(|id| tree.resolve(id)) else {
            return;
        };
        let (value, _) = field.value(&settings);
        self.fill(field, value, true, window, cx);
        self.text(field).input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
    }

    /// "Inherit".
    pub(super) fn inherit(&mut self, field: Field, window: &mut Window, cx: &mut Context<Self>) {
        self.reset(field, window, cx);
        let tree = &self.workspace.read(cx).document.tree;
        let node = self.node.and_then(|id| tree.get(id));
        if node.is_some_and(|node| field.own_text(node).is_some())
            && let (Some(id), Ok(change)) = (self.node, field.parse(""))
        {
            self.run(make(id, change), Some(field), None, window, cx);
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
            Change::Own(change) => {
                let mut props = node.own.clone();
                change(&mut props);
                Command::SetProps { id, props }
            }
        })
    })
}
