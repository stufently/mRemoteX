//! Folders into which nothing comes.

use mrx_core::{Command, Document};

use crate::common::{move_to, run};
use crate::file::{PLAIN, dir, import, list, web};
use crate::look::{find, id};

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

    // Without the wish only those that are empty in the list, too.
    assert_eq!(import(&mut doc, PLAIN, list(nodes())).folders, 2);
    assert!(find(&doc, "empty too").is_some() && find(&doc, "full").is_none());
}

/// Its servers are here already, in the folder with the former name.
#[test]
fn renamed_folder_does_not_come_empty() {
    let mut doc = Document::default();
    let under = |name: &str| {
        let (outer, inner) = (name.to_owned(), format!("{name} inner"));
        vec![
            dir(&outer, None),
            web("one", Some(&outer)),
            dir(&inner, Some(&outer)),
            web("two", Some(&inner)),
        ]
    };
    import(&mut doc, PLAIN, list(under("old")));
    assert!(!import(&mut doc, PLAIN, list(under("new"))).changes_anything());

    // Something new brings the folders on its way, and no others.
    let nodes = vec![
        dir("new", None),
        web("one", Some("new")),
        dir("new inner", Some("new")),
        web("three", Some("new inner")),
        dir("side", Some("new")),
        web("two", Some("side")),
    ];
    let plan = import(&mut doc, PLAIN, list(nodes));
    assert_eq!((plan.folders, plan.servers), (2, 1));
    assert!(find(&doc, "side").is_none());
}

#[test]
fn folder_that_is_empty_in_the_file_comes() {
    let mut doc = Document::default();
    let nodes = vec![dir("a", None), dir("b", Some("a")), dir("c", None)];
    assert_eq!(import(&mut doc, PLAIN, list(nodes)).folders, 3);
}
