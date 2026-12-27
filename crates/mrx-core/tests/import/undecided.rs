//! Which folders need a key after an import.

use mrx_core::{AuthKind, Before, Command, Document, ImportNode, Props};

use crate::common::{folder, move_to, run, set_props, use_key};
use crate::file::{PLAIN, dir, heir, import, list, prod, rdp, web, web_with};
use crate::look::id;

/// Imports. The folders with the number of servers, and how many servers have no folder.
fn left(doc: &mut Document, nodes: Vec<ImportNode>) -> (Vec<(String, usize)>, usize) {
    let before = Before::of(doc);
    let file = list(nodes);
    let origins = file.nodes.iter().map(|node| node.origin.clone()).collect();
    import(doc, PLAIN, file);
    let found = before.undecided(&origins, &doc.tree);
    let folders = found.folders.into_iter();
    let folders = folders.map(|(id, servers)| (doc.tree.get(id).unwrap().name.clone(), servers));
    (folders.collect(), found.alone)
}

fn named(expected: &[(&str, usize)]) -> Vec<(String, usize)> {
    let expected = expected.iter();
    expected
        .map(|(name, servers)| ((*name).to_owned(), *servers))
        .collect()
}

#[test]
fn only_servers_without_a_password_count() {
    let mut doc = Document::default();
    let nodes = vec![
        dir("z", None),
        dir("inner", Some("z")),
        web("deep", Some("inner")),
        web("flat", Some("z")),
        web_with("own", Some("z"), "two"),
        prod(Some("one")),
        heir("heir", "prod"),
        dir("a", None),
        web("asks", Some("a")),
        dir("windows", None),
        rdp(web("win", Some("windows"))),
        dir("empty", None),
        web("top", None),
        web_with("top-own", None, "three"),
    ];
    let expected = (named(&[("z", 2), ("a", 1)]), 1);
    assert_eq!(left(&mut doc, nodes), expected);
}

/// The folder of the user is not the one of the file, and its other servers have no part in it.
#[test]
fn the_folder_counts_where_it_is_now() {
    let mut doc = Document::default();
    import(
        &mut doc,
        PLAIN,
        list(vec![
            dir("a", None),
            dir("b", Some("a")),
            web("old", Some("b")),
        ]),
    );
    let nodes = |new| {
        vec![
            dir("a", None),
            dir("b", Some("a")),
            web("old", Some("b")),
            web(new, Some("b")),
        ]
    };
    let mine = folder(&mut doc, None, "Mine");
    let a = id(&doc, "a");
    run(&mut doc, move_to(a, Some(mine)));
    assert_eq!(left(&mut doc, nodes("one")), (named(&[("a", 1)]), 0));

    let group = folder(&mut doc, Some(a), "Group");
    let b = id(&doc, "b");
    run(&mut doc, move_to(b, Some(group)));
    assert_eq!(left(&mut doc, nodes("two")), (named(&[("b", 1)]), 0));
    assert_eq!(left(&mut doc, nodes("two")), (named(&[]), 0));

    run(&mut doc, Command::Remove { id: a });
    assert_eq!(left(&mut doc, nodes("two")), (named(&[("a", 2)]), 0));
}

/// A folder out of another file has other servers, too.
#[test]
fn only_folders_of_this_file_count() {
    let mut doc = Document::default();
    import(&mut doc, PLAIN, list(vec![dir("other", None)]));
    let nodes = |new| vec![dir("a", None), dir("b", Some("a")), web(new, Some("b"))];
    import(&mut doc, PLAIN, list(nodes("one")));
    let [a, other] = ["a", "other"].map(|name| id(&doc, name));
    run(&mut doc, move_to(a, Some(other)));
    assert_eq!(left(&mut doc, nodes("two")), (named(&[("a", 1)]), 0));
}

/// The key of a folder above gets there.
#[test]
fn a_folder_that_only_wants_a_key_is_not_decided() {
    let mut doc = Document::default();
    let nodes = |new| vec![dir("a", None), dir("b", Some("a")), web(new, Some("b"))];
    import(&mut doc, PLAIN, list(nodes("one")));
    let b = id(&doc, "b");
    set_props(&mut doc, b, |own| own.auth = Some(AuthKind::KeyFile));
    assert_eq!(left(&mut doc, nodes("two")), (named(&[("a", 1)]), 0));
    set_props(&mut doc, b, |own| own.auth = Some(AuthKind::Password));
    assert_eq!(left(&mut doc, nodes("three")), (named(&[]), 0));
}

/// As in `Tree::resolve`, only the nearest way to log in counts, and only the nearest keys.
#[test]
fn a_nearer_way_to_log_in_hides_the_one_above() {
    let nodes = |new| {
        vec![
            dir("a", None),
            dir("b", Some("a")),
            dir("c", Some("b")),
            web(new, Some("c")),
        ]
    };
    let own = |auth, keys: Option<&str>| Props {
        auth,
        key_files: keys.map(|key| vec![key.into()]),
        ..Props::default()
    };
    let (password, key) = (Some(AuthKind::Password), Some(AuthKind::KeyFile));
    for (b, c, asks) in [
        (own(password, None), own(key, None), true),
        (own(key, None), own(password, None), false),
        (own(password, Some("key")), own(key, None), false),
        (own(password, None), own(key, Some("key")), false),
    ] {
        let mut doc = Document::default();
        import(&mut doc, PLAIN, list(nodes("one")));
        for (name, props) in [("b", b), ("c", c)] {
            let folder = id(&doc, name);
            set_props(&mut doc, folder, |own| *own = props);
        }
        let expected = if asks { named(&[("a", 1)]) } else { named(&[]) };
        assert_eq!(left(&mut doc, nodes("two")), (expected, 0));
    }

    // The new server itself only wants a key.
    let mut doc = Document::default();
    import(
        &mut doc,
        PLAIN,
        list(vec![dir("a", None), dir("b", Some("a"))]),
    );
    let b = id(&doc, "b");
    set_props(&mut doc, b, |own| own.auth = Some(AuthKind::Password));
    let mut wants_a_key = web("new", Some("b"));
    wants_a_key.own.auth = Some(AuthKind::KeyFile);
    let file = vec![dir("a", None), dir("b", Some("a")), wants_a_key];
    assert_eq!(left(&mut doc, file), (named(&[("a", 1)]), 0));
}

/// The key of a folder above would not get there.
#[test]
fn a_folder_with_a_login_of_its_own_is_decided() {
    let mut doc = Document::default();
    let nodes = |new| {
        vec![
            dir("a", None),
            dir("b", Some("a")),
            web(new, Some("b")),
            dir("c", Some("a")),
        ]
    };
    import(&mut doc, PLAIN, list(nodes("one")));
    let b = id(&doc, "b");
    use_key(&mut doc, b, "key");
    let mut second = nodes("two");
    second.push(web("three", Some("c")));
    assert_eq!(left(&mut doc, second), (named(&[("a", 1)]), 0));
    // At the top it is shown: another key can take its place.
    let a = id(&doc, "a");
    use_key(&mut doc, a, "key");
    let last = vec![dir("a", None), web("four", Some("a"))];
    assert_eq!(left(&mut doc, last), (named(&[("a", 1)]), 0));
}
