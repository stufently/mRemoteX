//! The list comes out of somebody's file: all of it is checked before anything is added.

use std::collections::BTreeMap;

use super::super::can_be_saved;
use super::Row;
use crate::address::{clean_description, clean_host, clean_line, clean_name};
use crate::command::CommandError;
use crate::import::{Expect, ExpectedPassword, Import, ImportNode};
use crate::origin::Origin;
use crate::tree::{MAX_TEXT_BYTES, NodeKind};

pub(super) fn rows(import: &Import) -> Result<Vec<Row<'_>>, CommandError> {
    let mut rows: Vec<Row> = Vec::with_capacity(import.nodes.len());
    let mut numbers = BTreeMap::new();
    for (number, node) in import.nodes.iter().enumerate() {
        // Only what stands before the node counts.
        let folder = |origin: &Origin| {
            let number: usize = *numbers.get(origin).ok_or(CommandError::BadImport)?;
            match rows[number].kind {
                NodeKind::Folder => Ok(number),
                NodeKind::Server { .. } | NodeKind::Foreign { .. } => {
                    Err(CommandError::ParentIsServer)
                }
            }
        };
        let parent = node.parent.as_ref().map(folder).transpose()?;
        let password_from = match &node.expects {
            Some(expects) => match &expects.password {
                ExpectedPassword::Folder(origin) => {
                    Some(folder(origin).map_err(|_| CommandError::BadImport)?)
                }
                ExpectedPassword::Own | ExpectedPassword::Ask => None,
            },
            None => None,
        };
        check_login(node)?;
        let row = Row {
            node,
            name: clean_name(&node.name).ok_or(CommandError::EmptyName)?,
            description: clean_description(&node.description)
                .ok_or(CommandError::BadDescription)?,
            kind: clean_kind(&node.kind)?,
            parent,
            password_from,
        };
        if numbers.insert(&node.origin, number).is_some() {
            return Err(CommandError::BadImport);
        }
        rows.push(row);
    }
    Ok(rows)
}

fn clean_kind(kind: &NodeKind) -> Result<NodeKind, CommandError> {
    let line = |text: &str| Some(clean_line(text)).filter(|line| line.len() <= MAX_TEXT_BYTES);
    Ok(match kind {
        NodeKind::Folder => NodeKind::Folder,
        NodeKind::Server { protocol, host } => NodeKind::Server {
            protocol: *protocol,
            host: clean_host(host).ok_or(CommandError::BadHost)?,
        },
        NodeKind::Foreign { protocol, host } => NodeKind::Foreign {
            protocol: line(protocol)
                .filter(|protocol| !protocol.is_empty())
                .ok_or(CommandError::BadImport)?,
            host: line(host).ok_or(CommandError::BadHost)?,
        },
    })
}

fn check_login(node: &ImportNode) -> Result<(), CommandError> {
    // The id of a saved secret would be the one of another node.
    if node.own.secrets().next().is_some() {
        return Err(CommandError::UnknownSecret);
    }
    if node.password.as_ref().is_some_and(|it| !can_be_saved(it)) {
        return Err(CommandError::BadPassword);
    }
    if node.own.port == Some(0) {
        return Err(CommandError::BadPort);
    }
    let Some(expects) = &node.expects else {
        return match node.kind {
            NodeKind::Folder => Ok(()),
            NodeKind::Server { .. } | NodeKind::Foreign { .. } => Err(CommandError::BadImport),
        };
    };
    if expects.port == Expect::Exactly(0) {
        return Err(CommandError::BadPort);
    }
    let has_password = node.password.is_some();
    let is_server = matches!(node.kind, NodeKind::Server { .. });
    let is_good = !(has_password && expects.password != ExpectedPassword::Own)
        && !(is_server && expects.port == Expect::FromFolder)
        && !(is_server && has_password && expects.user == Expect::FromFolder);
    is_good.then_some(()).ok_or(CommandError::BadImport)
}
