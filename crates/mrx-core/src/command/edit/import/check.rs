//! The list comes out of somebody's file: all of it is checked before anything is added.

mod branches;
mod limits;
mod login;

use std::collections::BTreeMap;

use super::Row;
use crate::address::{clean_description, clean_host, clean_line, clean_name};
use crate::command::CommandError;
use crate::import::{ExpectedPassword, Import, MAX_IMPORT_TEXT_BYTES};
use crate::origin::Origin;
use crate::tree::NodeKind;
use branches::Branches;

pub(super) fn rows(import: &Import) -> Result<Vec<Row<'_>>, CommandError> {
    let mut bytes = limits::check(import)?;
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
        login::check(node)?;
        let user = match &node.own.user {
            Some(user) => Some(user.as_str()).filter(|user| !user.is_empty()),
            None => parent.and_then(|parent| rows[parent].user),
        };
        // `keep_user` can write it to each such folder.
        if node.kind == NodeKind::Folder && node.password.is_some() && node.own.user.is_none() {
            bytes += user.map_or(0, str::len);
            if bytes > MAX_IMPORT_TEXT_BYTES {
                return Err(CommandError::BadImport);
            }
        }
        let row = Row {
            node,
            name: clean_name(&node.name).ok_or(CommandError::EmptyName)?,
            description: clean_description(&node.description)
                .ok_or(CommandError::BadDescription)?,
            kind: clean_kind(&node.kind)?,
            parent,
            password_from,
            user,
        };
        if numbers.insert(&node.origin, number).is_some() {
            return Err(CommandError::BadImport);
        }
        rows.push(row);
    }
    // Only a folder above can give its password.
    let branches = Branches::of(&rows);
    let is_above = |(number, row): (usize, &Row)| {
        let mut from = row.password_from.into_iter();
        from.all(|folder| branches.contains(folder, number))
    };
    if !rows.iter().enumerate().all(is_above) {
        return Err(CommandError::BadImport);
    }
    Ok(rows)
}

fn clean_kind(kind: &NodeKind) -> Result<NodeKind, CommandError> {
    Ok(match kind {
        NodeKind::Folder => NodeKind::Folder,
        NodeKind::Server { protocol, host } => NodeKind::Server {
            protocol: *protocol,
            host: clean_host(host).ok_or(CommandError::BadHost)?,
        },
        NodeKind::Foreign { protocol, host } => NodeKind::Foreign {
            protocol: Some(clean_line(protocol))
                .filter(|protocol| !protocol.is_empty())
                .ok_or(CommandError::BadImport)?,
            host: clean_line(host),
        },
    })
}
