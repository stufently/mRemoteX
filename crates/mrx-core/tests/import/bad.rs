//! A list that cannot be right is refused as a whole.

use std::rc::Rc;

use mrx_core::{
    Command, CommandError, Document, Expect, ExpectedPassword, ImportNode, ImportPlan, NodeKind,
    SecretSource,
};
use secrecy::SecretString;

use crate::common::{password_id, refused, save_password, server};
use crate::file::{FILL, dir, expected, heir, import, list, origin, prod, rdp, web, web_with};

fn with(mut node: ImportNode, change: impl FnOnce(&mut ImportNode)) -> ImportNode {
    change(&mut node);
    node
}

#[test]
fn bad_import_changes_nothing() {
    let mut doc = Document::default();
    let mine = server(&mut doc, None, "mine");
    save_password(&mut doc, mine, "secret");
    let stolen = SecretSource::Saved(password_id(&doc, mine));
    import(&mut doc, FILL, list(vec![dir("known", None)]));

    let foreign = |protocol: &str, host: &str| NodeKind::Foreign {
        protocol: protocol.to_owned(),
        host: host.to_owned(),
    };
    let long = "x".repeat(4097);
    let bad = CommandError::BadImport;
    let cases = [
        // The order and the origins.
        (vec![web("a", Some("b")), dir("b", None)], bad.clone()),
        (vec![web("a", Some("known"))], bad.clone()),
        (vec![dir("a", Some("a"))], bad.clone()),
        (vec![dir("a", None), web("a", None)], bad.clone()),
        (
            vec![web("a", None), web("b", Some("a"))],
            CommandError::ParentIsServer,
        ),
        // Texts and numbers.
        (
            vec![with(web("a", None), |node| node.name = " \n".to_owned())],
            CommandError::EmptyName,
        ),
        (
            vec![with(web("a", None), |node| node.description = long.clone())],
            CommandError::BadDescription,
        ),
        (vec![web("a b", None)], CommandError::BadHost),
        (
            vec![with(rdp(web("a", None)), |node| {
                node.kind = foreign("RDP", &long);
            })],
            CommandError::BadHost,
        ),
        (
            vec![with(web("a", None), |node| node.kind = foreign("\t", ""))],
            bad.clone(),
        ),
        (
            vec![with(dir("a", None), |node| node.own.port = Some(0))],
            CommandError::BadPort,
        ),
        (
            vec![with(web("a", None), |node| {
                expected(node).port = Expect::Exactly(0);
            })],
            CommandError::BadPort,
        ),
        // Passwords.
        (
            vec![web_with("a", None, "two\nlines")],
            CommandError::BadPassword,
        ),
        (vec![prod(Some(&long))], CommandError::BadPassword),
        (
            vec![with(web("a", None), |node| {
                node.own.password = Some(stolen)
            })],
            CommandError::UnknownSecret,
        ),
        (
            vec![with(dir("a", None), |node| {
                node.own.passphrase = Some(stolen);
            })],
            CommandError::UnknownSecret,
        ),
        // Logins that would let a password go astray.
        (
            vec![with(web("a", None), |node| node.expects = None)],
            bad.clone(),
        ),
        (vec![dir("b", None), heir("a", "b")], bad.clone()),
        (
            vec![with(web("a", None), |node| {
                node.password = Some(SecretString::from("one"));
            })],
            bad.clone(),
        ),
        (
            vec![with(web_with("a", None, "one"), |node| {
                expected(node).user = Expect::FromFolder;
            })],
            bad.clone(),
        ),
        (
            vec![with(web("a", None), |node| {
                expected(node).port = Expect::FromFolder;
            })],
            bad.clone(),
        ),
        (
            vec![
                web("b", None),
                with(web("a", None), |node| {
                    expected(node).password = ExpectedPassword::Folder(origin("b"));
                }),
            ],
            bad,
        ),
    ];
    for (number, (nodes, error)) in cases.into_iter().enumerate() {
        // The good nodes around it do not come either.
        let mut all = vec![web("good", None)];
        all.extend(nodes);
        all.push(web("last", None));
        let import = Rc::new(list(all));
        assert!(doc.plan_import(&import, FILL) == ImportPlan::default());
        let options = FILL;
        let found = refused(&mut doc, Command::Import { import, options });
        assert_eq!(found, error, "case {number}");
    }
}
