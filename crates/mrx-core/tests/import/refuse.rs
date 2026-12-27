//! A list that must be refused, by the plan and by the command alike.

use std::rc::Rc;

use mrx_core::{Command, CommandError, Document, ImportNode};

use crate::common::refused;
use crate::file::{FILL, list};

pub fn with(mut node: ImportNode, change: impl FnOnce(&mut ImportNode)) -> ImportNode {
    change(&mut node);
    node
}

pub fn refuse(doc: &mut Document, nodes: Vec<ImportNode>) -> CommandError {
    let (import, options) = (Rc::new(list(nodes)), FILL);
    let planned = doc.plan_import(&import, options).err();
    let error = refused(doc, Command::Import { import, options });
    assert_eq!(planned, Some(error.clone()));
    error
}
