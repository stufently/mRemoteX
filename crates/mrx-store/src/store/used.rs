//! Which saved passwords the tree uses.

use std::collections::BTreeSet;

use mrx_core::{Document, NodeId, Props, SecretId, SecretKind, SecretSource, Secrets, Tree};

use super::Warning;

/// Every place in the tree that names a saved value.
pub(super) fn saved_secrets(tree: &Tree) -> Vec<(NodeId, SecretKind, SecretId)> {
    let mut found = Vec::new();
    let mut open = tree.children(None).to_vec();
    while let Some(id) = open.pop() {
        open.extend(tree.children(Some(id)));
        let Some(node) = tree.get(id) else { continue };
        let Props {
            password,
            passphrase,
            ..
        } = &node.own;
        for (kind, source) in [
            (SecretKind::Password, password),
            (SecretKind::Passphrase, passphrase),
        ] {
            if let Some(SecretSource::Saved(secret)) = source {
                found.push((id, kind, *secret));
            }
        }
    }
    found
}

pub(super) fn only(secrets: &Secrets, ids: &BTreeSet<SecretId>) -> Secrets {
    let used = secrets.iter().filter(|(id, _)| ids.contains(id));
    used.map(|(id, value)| (id, value.clone())).collect()
}

/// The values that the tree needs, and no others.
pub(crate) fn used(tree: &Tree, secrets: &Secrets) -> Secrets {
    let ids = saved_secrets(tree).into_iter().map(|(.., id)| id);
    only(secrets, &ids.collect())
}

pub(crate) fn missing_secrets(document: &Document) -> Vec<Warning> {
    let saved = saved_secrets(&document.tree).into_iter();
    let missing = saved.filter(|(.., id)| document.secrets.get(*id).is_none());
    missing
        .map(|(node, kind, _)| Warning::SecretMissing(node, kind))
        .collect()
}
