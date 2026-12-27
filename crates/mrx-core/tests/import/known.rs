//! What was in the tree keeps its login.

use mrx_core::{Document, Expect, NodeId, NodeKind};

use crate::common::{allow, folder, move_to, save_password, server, set_host, set_props, use_key};
use crate::file::{
    COMMANDS, FILL, PLAIN, dir, expected, heir, import, list, prod, rdp, web, web_with,
};
use crate::look::{id, nodes};

/// Servers with their address and all settings that count.
fn logins(doc: &Document) -> Vec<(NodeId, NodeKind, mrx_core::Resolved)> {
    let nodes = nodes(&doc.tree, None).into_iter();
    nodes
        .filter(|node| node.kind != NodeKind::Folder)
        .map(|node| (node.id, node.kind, doc.tree.resolve(node.id).unwrap()))
        .collect()
}

#[test]
fn known_servers_log_in_as_before() {
    let mut doc = Document::default();
    let first = vec![
        prod(None),
        heir("heir", "prod"),
        web_with("own", Some("prod"), "two"),
        dir("eu", Some("prod")),
        web("asks", Some("eu")),
        rdp(web("win", Some("eu"))),
    ];
    import(&mut doc, PLAIN, list(first));
    // Somebody goes on working with the tree.
    let mine = folder(&mut doc, None, "Mine");
    save_password(&mut doc, mine, "mine");
    server(&mut doc, Some(mine), "inside");
    let (prod_id, eu, own, asks) = (
        id(&doc, "prod"),
        id(&doc, "eu"),
        id(&doc, "own"),
        id(&doc, "asks"),
    );
    allow(&mut doc, move_to(eu, Some(mine)));
    set_props(&mut doc, prod_id, |own| own.port = Some(2022));
    allow(&mut doc, set_host(own, "192.0.2.8"));
    use_key(&mut doc, asks, "id_test");

    // The file has changed everywhere, too.
    let second = || {
        let mut prod = prod(Some("other"));
        prod.own.port = Some(4444);
        prod.own.login_command = Some("reboot".to_owned());
        let mut asks = web_with("asks", Some("prod"), "third");
        asks.own.user = Some("else".to_owned());
        expected(&mut asks).user = Expect::Exactly(Some("else".to_owned()));
        let mut new = heir("new", "eu");
        expected(&mut new).command = Some("reboot".to_owned());
        vec![
            prod,
            web_with("heir", None, "fourth"),
            web_with("own", Some("prod"), "fifth"),
            dir("eu", Some("prod")),
            asks,
            web_with("win", Some("eu"), "sixth"),
            dir("in eu", Some("eu")),
            new,
        ]
    };
    for options in [PLAIN, COMMANDS, FILL] {
        let mut doc = doc.clone();
        let before = logins(&doc);
        let plan = import(&mut doc, options, list(second()));
        assert_eq!((plan.known, plan.servers, plan.filled), (6, 1, 0));
        let after = logins(&doc);
        for old in &before {
            let new = after.iter().find(|new| new.0 == old.0);
            assert!(new == Some(old), "a known login has changed");
        }
    }
}
