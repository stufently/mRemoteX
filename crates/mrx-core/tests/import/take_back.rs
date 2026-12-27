//! An import that could not be saved goes, and with it nothing else.

use mrx_core::{Before, Command, Document, NodeId, SecretKind, SecretSource, Tree};

use crate::common::{
    allow, move_to, run, save_password, secret, server, set_host, set_props, text,
};
use crate::file::{FILL, PLAIN, import, list, web, web_with};
use crate::look::{id, nodes};

/// Every saved password with the name of its node.
fn saved(doc: &Document) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for node in nodes(&doc.tree, None) {
        if let Some(SecretSource::Saved(secret)) = node.own.password {
            found.push((node.name, text(doc, secret).unwrap().to_owned()));
        }
    }
    found.sort();
    found
}

/// Two servers of the user, one that came with an earlier import, and now a second import.
fn imported() -> (Document, Before, Tree) {
    let mut doc = Document::default();
    let old = server(&mut doc, None, "older");
    server(&mut doc, None, "other");
    save_password(&mut doc, old, "first");
    import(&mut doc, PLAIN, list(vec![web("here", None)]));
    let before = Before::of(&doc);
    let nodes = vec![
        web_with("here", None, "filled"),
        web_with("new", None, "two"),
    ];
    assert_eq!(import(&mut doc, FILL, list(nodes)).filled, 1);
    let after = doc.tree.clone();
    (doc, before, after)
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    let pairs = expected.iter();
    pairs
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect()
}

#[test]
fn what_was_there_comes_back() {
    let (mut doc, before, after) = imported();
    assert_eq!(saved(&doc).len(), 3);
    assert!(doc.take_back(before, &after));
    assert!(doc.tree.find("new").is_empty());
    assert_eq!(saved(&doc), pairs(&[("older", "first")]));
    assert_eq!(doc.secrets.iter().count(), 1, "a password of nobody");
}

/// Somebody has typed them in a tab meanwhile.
#[test]
fn passwords_that_were_saved_since_stay() {
    let (mut doc, before, after) = imported();
    for (name, password) in [("older", "second"), ("other", "third"), ("here", "own")] {
        let node = doc.tree.find(name)[0];
        save_password(&mut doc, node, password);
    }
    let new = id(&doc, "new");
    save_password(&mut doc, new, "gone");
    let older = doc.tree.find("older")[0];
    run(
        &mut doc,
        secret(older, SecretKind::Passphrase, Some("phrase")),
    );
    assert!(doc.take_back(before, &after));
    let Some(SecretSource::Saved(phrase)) = doc.tree.get(older).unwrap().own.passphrase else {
        panic!("the passphrase is lost");
    };
    assert_eq!(text(&doc, phrase), Some("phrase"));
    let expected = [("here", "own"), ("older", "second"), ("other", "third")];
    assert_eq!(saved(&doc), pairs(&expected));
    assert_eq!(doc.secrets.iter().count(), 4);

    let (mut doc, before, after) = imported();
    let older = doc.tree.find("older")[0];
    allow(&mut doc, secret(older, SecretKind::Password, None));
    assert!(doc.take_back(before, &after));
    assert_eq!(saved(&doc), pairs(&[]), "it was removed");
}

#[test]
fn a_tree_that_has_changed_since_stays() {
    type Change = fn(&mut Document, NodeId);
    let changes: [Change; 6] = [
        |doc, id| {
            let name = "x".to_owned();
            run(doc, Command::Rename { id, name });
        },
        |doc, id| allow(doc, set_host(id, "192.0.2.9")),
        |doc, id| set_props(doc, id, |own| own.port = Some(2022)),
        |doc, id| {
            run(doc, Command::Remove { id });
        },
        |doc, _| {
            server(doc, None, "later");
        },
        |doc, id| {
            // Only the order.
            run(doc, move_to(id, None));
        },
    ];
    for (number, change) in changes.into_iter().enumerate() {
        let (mut doc, before, after) = imported();
        let older = doc.tree.find("older")[0];
        change(&mut doc, older);
        let now = doc.clone();
        assert!(!doc.take_back(before, &after), "{number}");
        assert!(doc == now, "{number}");
    }
}
