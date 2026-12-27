//! How much an import can have. What is in the tree already does not count.

use mrx_core::{
    CommandError, Document, Expect, ImportNode, MAX_IMPORT_NODES, MAX_IMPORT_TEXT_BYTES,
    MAX_IMPORT_VALUE_BYTES, NodeKind,
};
use secrecy::SecretString;

use crate::common::{server, set_props};
use crate::file::{PLAIN, dir, expected, import, list, origin, prod, rdp, web, web_with};
use crate::refuse::{refuse, with};

fn text(bytes: usize) -> String {
    "x".repeat(bytes)
}

#[test]
fn each_value_has_a_limit() {
    let bad = CommandError::BadImport;
    type Set = fn(&mut ImportNode, String);
    let cases: [(Set, CommandError); 11] = [
        (|node, text| node.origin = origin(&text), bad.clone()),
        (|node, text| node.name = text, bad.clone()),
        (
            |node, text| node.description = text,
            CommandError::BadDescription,
        ),
        (
            |node, host| {
                node.kind = NodeKind::Foreign {
                    protocol: "RDP".to_owned(),
                    host,
                };
            },
            CommandError::BadHost,
        ),
        (
            |node, protocol| {
                node.kind = NodeKind::Foreign {
                    protocol,
                    host: String::new(),
                };
            },
            bad.clone(),
        ),
        (
            |node, text| {
                node.own.user = Some(text.clone());
                expected(node).user = Expect::Exactly(Some(text));
            },
            bad.clone(),
        ),
        (
            |node, text| {
                node.own.user = None;
                expected(node).user = Expect::Exactly(Some(text));
            },
            bad.clone(),
        ),
        (
            |node, text| {
                node.own.login_command = Some(text.clone());
                expected(node).command = Some(text);
            },
            bad.clone(),
        ),
        (
            |node, text| expected(node).command = Some(text),
            bad.clone(),
        ),
        (
            |node, text| node.own.key_files = Some(vec!["a".into(), text.into()]),
            bad,
        ),
        (
            |node, text| *node = web_with("a", None, &text),
            CommandError::BadPassword,
        ),
    ];
    for (number, (set, error)) in cases.into_iter().enumerate() {
        let node = |bytes| with(web("a", None), |node| set(node, text(bytes)));
        let fits = vec![node(MAX_IMPORT_VALUE_BYTES)];
        import(&mut Document::default(), PLAIN, list(fits));
        let found = refuse(
            &mut Document::default(),
            vec![node(MAX_IMPORT_VALUE_BYTES + 1)],
        );
        assert_eq!(found, error, "case {number}");
    }
    let host = with(web("a", None), |node| {
        if let NodeKind::Server { host, .. } = &mut node.kind {
            *host = text(MAX_IMPORT_VALUE_BYTES + 1);
        }
    });
    let error = refuse(&mut Document::default(), vec![host]);
    assert_eq!(error, CommandError::BadHost);
}

#[test]
fn user_and_command_are_one_line() {
    for bad in ["a\nb", "a\r", "\tb", "a\u{1b}[0m", "a\u{2028}b"] {
        let text = || bad.to_owned();
        let nodes = [
            with(web("a", None), |node| {
                node.own.user = Some(text());
                expected(node).user = Expect::Exactly(Some(text()));
            }),
            with(rdp(web("a", None)), |node| {
                node.own.user = None;
                expected(node).user = Expect::Exactly(Some(text()));
            }),
            with(web("a", None), |node| expected(node).command = Some(text())),
            with(prod(None), |node| node.own.user = Some(text())),
            with(prod(None), |node| node.own.login_command = Some(text())),
        ];
        for node in nodes {
            let error = refuse(&mut Document::default(), vec![node]);
            assert_eq!(error, CommandError::BadImport);
        }
    }
}

#[test]
fn number_of_nodes_has_a_limit() {
    let nodes = (0..=MAX_IMPORT_NODES).map(|number| dir(&number.to_string(), None));
    let error = refuse(&mut Document::default(), nodes.collect());
    assert_eq!(error, CommandError::BadImport);
}

/// Folders with exactly so many bytes of text.
fn folders(mut bytes: usize) -> Vec<ImportNode> {
    let mut nodes = Vec::new();
    while bytes > 0 {
        let mut node = dir(&format!("{:06}", nodes.len()), None);
        // The key and the name.
        bytes -= 12;
        let rest = bytes.min(MAX_IMPORT_VALUE_BYTES);
        // The next one needs room, too.
        let rest = if bytes - rest < 12 && bytes != rest {
            rest - 12
        } else {
            rest
        };
        node.description = text(rest);
        bytes -= rest;
        nodes.push(node);
    }
    nodes
}

#[test]
fn all_texts_together_have_a_limit() {
    let fits = folders(MAX_IMPORT_TEXT_BYTES);
    assert!(Document::default().plan_import(&list(fits), PLAIN).is_ok());
    let error = refuse(&mut Document::default(), folders(MAX_IMPORT_TEXT_BYTES + 1));
    assert_eq!(error, CommandError::BadImport);

    // A password counts as well, and so does what is only expected.
    let half = MAX_IMPORT_TEXT_BYTES / MAX_IMPORT_VALUE_BYTES / 2;
    let value = || text(MAX_IMPORT_VALUE_BYTES);
    let nodes = (0..half).map(|number| {
        with(web_with(&number.to_string(), None, "one"), |node| {
            node.password = Some(SecretString::from(value()));
            expected(node).command = Some(value());
        })
    });
    let error = refuse(&mut Document::default(), nodes.collect());
    assert_eq!(error, CommandError::BadImport);
}

#[test]
fn nodes_of_the_tree_do_not_count() {
    let mut doc = Document::default();
    let mine = server(&mut doc, None, "mine");
    set_props(&mut doc, mine, |own| {
        own.login_command = Some(format!("{}\nexit", text(MAX_IMPORT_VALUE_BYTES)));
    });
    assert_eq!(
        import(&mut doc, PLAIN, list(vec![web("a", None)])).servers,
        1
    );
}
