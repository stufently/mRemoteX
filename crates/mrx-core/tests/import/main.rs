//! An import adds what is new and leaves the rest alone.

mod auth;
mod bad;
mod commands;
#[path = "../common/mod.rs"]
mod common;
mod contradictions;
mod deep;
mod file;
mod fill;
mod foreign;
mod known;
mod limits;
mod logins;
mod look;
mod refuse;
mod size;
mod users;

use common::{allow, folder, move_to, names, run, save_password, server, set_host};
use file::{FILL, PLAIN, dir, heir, import, list, origin, prod, rdp, web, web_with};
use look::{find, id, own};
use mrx_core::{Command, Document, ImportPlan, Node};

fn node<'a>(doc: &'a Document, key: &str) -> &'a Node {
    doc.tree.get(id(doc, key)).unwrap()
}

#[test]
fn first_import_adds_everything() {
    let mut doc = Document::default();
    server(&mut doc, None, "mine");
    let mut first = web("web", Some("prod"));
    first.name = " web\n01 ".to_owned();
    first.description = "two\nlines".to_owned();
    let nodes = vec![
        prod(Some("one")),
        first,
        rdp(web_with("win", Some("prod"), "two")),
        web("top", None),
    ];
    let plan = import(&mut doc, PLAIN, list(nodes));
    assert!(
        plan == ImportPlan {
            folders: 1,
            servers: 2,
            foreign: [("RDP".to_owned(), 1)].into(),
            passwords: 2,
            ..ImportPlan::default()
        }
    );
    assert_eq!(names(&doc.tree, None), ["mine", "prod", "top"]);
    assert_eq!(node(&doc, "web").name, "web 01");
    assert_eq!(node(&doc, "web").description, "two lines");
}

/// `import` compares each plan with the trees before and after. Here all numbers are there.
#[test]
fn plan_is_what_apply_does() {
    let mut doc = Document::default();
    let first = vec![prod(None), web("web", None), dir("us", Some("prod"))];
    import(&mut doc, PLAIN, list(first));
    let us = id(&doc, "us");
    save_password(&mut doc, us, "not yours");
    let nodes = vec![
        prod(None),
        web_with("web", None, "late"),
        dir("eu", Some("prod")),
        heir("db", "eu"),
        dir("us", Some("prod")),
        rdp(web_with("win", Some("us"), "two")),
        heir("astray", "us"),
    ];
    let plan = import(&mut doc, FILL, list(nodes));
    assert!(
        plan == ImportPlan {
            folders: 1,
            servers: 2,
            foreign: [("RDP".to_owned(), 1)].into(),
            known: 3,
            passwords: 1,
            filled: 1,
            foreign_password: vec![origin("astray")],
            ..ImportPlan::default()
        }
    );
}

#[test]
fn second_import_adds_nothing() {
    let mut doc = Document::default();
    let nodes = || vec![prod(Some("one")), heir("web", "prod"), web("db", None)];
    import(&mut doc, PLAIN, list(nodes()));
    let own = folder(&mut doc, None, "Mine");
    let web = id(&doc, "web");
    let name = "renamed".to_owned();
    run(&mut doc, Command::Rename { id: web, name });
    allow(&mut doc, set_host(web, "192.0.2.7"));
    allow(&mut doc, move_to(web, Some(own)));

    let before = doc.clone();
    let plan = import(&mut doc, PLAIN, list(nodes()));
    assert!(before == doc);
    assert_eq!(plan.known, 3);
    assert!(!plan.changes_anything());
}

#[test]
fn new_server_goes_to_the_moved_folder() {
    let mut doc = Document::default();
    import(
        &mut doc,
        PLAIN,
        list(vec![dir("a", None), web("one", Some("a"))]),
    );
    let mine = folder(&mut doc, None, "Mine");
    let moved = move_to(id(&doc, "a"), Some(mine));
    run(&mut doc, moved);
    let nodes = vec![dir("a", None), web("two", Some("a")), web("one", Some("a"))];
    import(&mut doc, PLAIN, list(nodes));
    assert_eq!(names(&doc.tree, Some(id(&doc, "a"))), ["one", "two"]);
    assert_eq!(names(&doc.tree, None), ["Mine"]);
}

#[test]
fn deleted_node_comes_back() {
    let mut doc = Document::default();
    let nodes = || vec![dir("a", None), web("one", Some("a")), web("two", Some("a"))];
    import(&mut doc, PLAIN, list(nodes()));
    let one = id(&doc, "one");
    run(&mut doc, Command::Remove { id: one });
    assert_eq!(import(&mut doc, PLAIN, list(nodes())).servers, 1);
    assert_eq!(names(&doc.tree, Some(id(&doc, "a"))), ["two", "one"]);

    let a = id(&doc, "a");
    run(&mut doc, Command::Remove { id: a });
    let plan = import(&mut doc, PLAIN, list(nodes()));
    assert_eq!((plan.folders, plan.servers), (1, 2));
}

#[test]
fn order_is_kept() {
    let mut doc = Document::default();
    server(&mut doc, None, "mine");
    let nodes = vec![
        web("z", None),
        dir("b", None),
        dir("a", None),
        web("4", Some("b")),
        web("9", Some("a")),
        web("3", Some("b")),
        web("c", None),
    ];
    import(&mut doc, PLAIN, list(nodes));
    assert_eq!(names(&doc.tree, None), ["mine", "z", "b", "a", "c"]);
    assert_eq!(names(&doc.tree, Some(id(&doc, "b"))), ["4", "3"]);
}

#[test]
fn empty_folder_is_skipped_when_asked() {
    let nodes = || {
        vec![
            dir("full", None),
            dir("inner", Some("full")),
            web("web", Some("inner")),
            dir("empty", None),
            dir("empty too", Some("empty")),
        ]
    };
    let mut doc = Document::default();
    let mut asked = list(nodes());
    asked.skip_empty_folders = true;
    assert_eq!(import(&mut doc, PLAIN, asked).folders, 2);
    assert!(find(&doc, "empty").is_none());

    // What was in it is somewhere else now: it stays away.
    let web = id(&doc, "web");
    run(&mut doc, move_to(web, None));
    let full = id(&doc, "full");
    run(&mut doc, Command::Remove { id: full });
    let mut asked = list(nodes());
    asked.skip_empty_folders = true;
    assert!(!import(&mut doc, PLAIN, asked).changes_anything());

    assert_eq!(import(&mut doc, PLAIN, list(nodes())).folders, 4);
}

#[test]
fn new_top_server_ignores_the_rest_of_the_tree() {
    let mut doc = Document::default();
    server(&mut doc, None, "mine");
    import(&mut doc, PLAIN, list(vec![web("new", None)]));
    assert!(*own(&doc, "new") == web("new", None).own);
}
