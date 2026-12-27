//! Builds documents with commands and checks after each that the secrets still fit.
#![allow(dead_code)] // Every test file uses only a part of it.

use std::collections::BTreeSet;

use mrx_core::{
    AuthKind, Command, CommandError, Document, LoginChange, NodeId, NodeKind, Props, SecretId,
    SecretKind, SecretSource, Tree,
};
use secrecy::{ExposeSecret, SecretString};

pub fn run(doc: &mut Document, command: Command) -> Option<NodeId> {
    let created = doc.apply(command, LoginChange::Refuse).unwrap();
    assert_secrets_fit(doc);
    created
}

pub fn allow(doc: &mut Document, command: Command) {
    doc.apply(command, LoginChange::Allow).unwrap();
    assert_secrets_fit(doc);
}

/// Runs a command that must fail and must not change anything.
pub fn refused(doc: &mut Document, command: Command) -> CommandError {
    let before = doc.clone();
    let error = doc.apply(command, LoginChange::Refuse).unwrap_err();
    assert!(before == *doc, "a refused command changed the document");
    error
}

pub fn folder(doc: &mut Document, parent: Option<NodeId>, name: &str) -> NodeId {
    let name = name.to_owned();
    run(doc, Command::AddFolder { parent, name }).unwrap()
}

pub fn server(doc: &mut Document, parent: Option<NodeId>, name: &str) -> NodeId {
    let command = Command::AddServer {
        parent,
        name: name.to_owned(),
        host: format!("{name}.example"),
    };
    run(doc, command).unwrap()
}

/// Changes some own settings and keeps the rest.
pub fn with_props(doc: &Document, id: NodeId, change: impl FnOnce(&mut Props)) -> Command {
    let mut props = doc.tree.get(id).unwrap().own.clone();
    change(&mut props);
    Command::SetProps { id, props }
}

pub fn set_props(doc: &mut Document, id: NodeId, change: impl FnOnce(&mut Props)) {
    let command = with_props(doc, id, change);
    allow(doc, command);
}

pub fn use_key(doc: &mut Document, id: NodeId, path: &str) {
    set_props(doc, id, |own| {
        own.auth = Some(AuthKind::KeyFile);
        own.key_files = Some(vec![path.into()]);
    });
}

pub fn secret(id: NodeId, kind: SecretKind, value: Option<&str>) -> Command {
    let value = value.map(SecretString::from);
    Command::SetSecret { id, kind, value }
}

pub fn save_password(doc: &mut Document, id: NodeId, value: &str) -> SecretId {
    run(doc, secret(id, SecretKind::Password, Some(value)));
    password_id(doc, id)
}

pub fn password_id(doc: &Document, id: NodeId) -> SecretId {
    match doc.tree.get(id).unwrap().own.password {
        Some(SecretSource::Saved(secret)) => secret,
        _ => panic!("no saved password"),
    }
}

pub fn text(doc: &Document, id: SecretId) -> Option<&str> {
    doc.secrets.get(id).map(|value| value.expose_secret())
}

pub fn move_to(id: NodeId, parent: Option<NodeId>) -> Command {
    let index = usize::MAX;
    Command::Move { id, parent, index }
}

pub fn set_host(id: NodeId, host: &str) -> Command {
    let host = host.to_owned();
    Command::SetHost { id, host }
}

pub fn host(doc: &Document, id: NodeId) -> &str {
    match &doc.tree.get(id).unwrap().kind {
        NodeKind::Server { host, .. } => host,
        NodeKind::Folder | NodeKind::Foreign { .. } => panic!("not a server"),
    }
}

pub fn names(tree: &Tree, parent: Option<NodeId>) -> Vec<&str> {
    let children = tree.children(parent).iter();
    children
        .map(|&id| tree.get(id).unwrap().name.as_str())
        .collect()
}

/// Every secret has exactly one place in the tree, and every place has its secret.
fn assert_secrets_fit(doc: &Document) {
    let mut used = Vec::new();
    let mut open = doc.tree.children(None).to_vec();
    while let Some(id) = open.pop() {
        open.extend(doc.tree.children(Some(id)));
        let own = &doc.tree.get(id).unwrap().own;
        for source in [own.password, own.passphrase] {
            if let Some(SecretSource::Saved(secret)) = source {
                used.push(secret);
            }
        }
    }
    let unique: BTreeSet<_> = used.iter().copied().collect();
    assert_eq!(unique.len(), used.len(), "a secret is used twice");
    let stored: BTreeSet<_> = doc.secrets.iter().map(|(id, _)| id).collect();
    assert_eq!(unique, stored);
}
