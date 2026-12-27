//! Adds what the tree does not have yet. The plan comes from here, too, so it is never
//! another calculation. Every step goes once through the list.

mod check;
mod login;
mod place;

use std::collections::BTreeMap;

use super::Edit;
use crate::command::CommandError;
use crate::import::{Import, ImportNode, ImportOptions, ImportPlan};
use crate::origin::Origin;
use crate::props::{SecretId, SecretSource};
use crate::tree::{Node, NodeId, NodeKind};
use place::Place;

/// A node of the list with its texts as the tree keeps them.
struct Row<'a> {
    node: &'a ImportNode,
    name: String,
    description: String,
    kind: NodeKind,
    /// Its place in the list, before this one.
    parent: Option<usize>,
    /// The folder whose password it has in the file.
    password_from: Option<usize>,
    /// Its own user or the one of the nearest folder above it in the list that names one.
    user: Option<&'a str>,
}

impl Edit<'_> {
    pub(in crate::command) fn import(
        &mut self,
        import: &Import,
        options: ImportOptions,
    ) -> Result<ImportPlan, CommandError> {
        let rows = check::rows(import)?;
        let mut ids = self.known(&rows);
        let places = place::places(&rows, &ids, &self.tree, import.skip_empty_folders);
        let mut plan = ImportPlan::default();
        // Folders whose user is not the one of the list, so their password may not be either.
        let mut has_other_user = vec![false; rows.len()];
        for (number, (row, place)) in rows.iter().zip(places).enumerate() {
            match place {
                Place::Known(id) => {
                    plan.known += 1;
                    if options.fill_passwords && self.fill(id, row) {
                        plan.filled += 1;
                    }
                }
                Place::New { .. } => {
                    let parent = row.parent.and_then(|parent| ids[parent]);
                    let parent = parent.and_then(|id| place::folder_at(&self.tree, id));
                    let id = self.add_row(row, parent, options);
                    ids[number] = Some(id);
                    self.keep_user(id, row);
                    let password_from = row.password_from.and_then(|folder| ids[folder]);
                    let is_for_other = row.password_from.is_some_and(|it| has_other_user[it]);
                    if self.match_login(id, row, password_from, is_for_other, options) {
                        plan.foreign_password.push(row.node.origin.clone());
                    }
                    count(row, &mut plan);
                }
                Place::TooDeep => plan.too_deep.push(row.node.origin.clone()),
                Place::Empty => {}
            }
            // Before anything that can be in the folder.
            if row.kind == NodeKind::Folder
                && let Some(now) = ids[number].and_then(|id| self.tree.resolve(id))
            {
                has_other_user[number] = now.user.value.as_deref() != row.user;
            }
        }
        Ok(plan)
    }

    /// The nodes of the list that are in the tree, wherever they are now.
    fn known(&self, rows: &[Row]) -> Vec<Option<NodeId>> {
        let nodes = self.tree.nodes();
        let known: BTreeMap<&Origin, NodeId> = nodes
            .filter_map(|node| Some((node.origin.as_ref()?, node.id)))
            .collect();
        let rows = rows.iter();
        rows.map(|row| known.get(&row.node.origin).copied())
            .collect()
    }

    fn add_row(&mut self, row: &Row, parent: Option<NodeId>, options: ImportOptions) -> NodeId {
        let id = NodeId::random();
        let mut own = row.node.own.clone();
        if !options.commands {
            own.login_command = None;
        }
        if let Some(password) = self.new_password(row) {
            own.password = Some(password);
        }
        let node = Node {
            id,
            parent,
            name: row.name.clone(),
            kind: row.kind.clone(),
            description: row.description.clone(),
            origin: Some(row.node.origin.clone()),
            own,
        };
        self.tree.insert(node, usize::MAX);
        id
    }

    /// The password of the node in the file under a new id.
    fn new_password(&mut self, row: &Row) -> Option<SecretSource> {
        let value = row.node.password.clone()?;
        let secret = SecretId::random();
        self.added.push((secret, value));
        Some(SecretSource::Saved(secret))
    }
}

fn count(row: &Row, plan: &mut ImportPlan) {
    plan.passwords += usize::from(row.node.password.is_some());
    match &row.kind {
        NodeKind::Folder => plan.folders += 1,
        NodeKind::Server { .. } => plan.servers += 1,
        NodeKind::Foreign { protocol, .. } => {
            *plan.foreign.entry(protocol.clone()).or_default() += 1;
        }
    }
}
