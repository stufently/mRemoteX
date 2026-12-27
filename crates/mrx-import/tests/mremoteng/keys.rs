//! By which key a second import finds a node.

use mrx_core::{Document, Origin, OriginSource};

use crate::check::{contents, import, node};
use crate::sample::{Item, folder, ssh};

fn keys(items: &[Item]) -> Vec<Origin> {
    let nodes = contents(items).import.nodes;
    nodes.into_iter().map(|node| node.origin).collect()
}

fn of(key: &str) -> Origin {
    Origin {
        source: OriginSource::MremoteNg,
        key: key.to_owned(),
    }
}

#[test]
fn id_is_the_key_of_a_server() {
    let renamed = ssh("new").with("Id", "id-web");
    assert!(keys(&[ssh("web")]) == [of("id-web")]);
    assert!(keys(&[folder("a", vec![renamed])])[1] == of("id-web"));
}

#[test]
fn same_id_is_numbered() {
    let same = |name| ssh(name).with("Id", "one");
    // The third one has the key that the second would get.
    let items = [
        same("a"),
        ssh("b").with("Id", "one#2"),
        same("c"),
        same("d"),
    ];
    let expected = ["one", "one#2", "one#3", "one#4"].map(of);
    assert!(keys(&items) == expected);
}

/// mRemoteNG gave folders a new one each time it read the file.
#[test]
fn new_id_of_a_folder_changes_nothing() {
    let items =
        |id| [folder("a", vec![folder("b", vec![ssh("web")]).with("Id", id)]).with("Id", id)];
    assert!(keys(&items("one")) == keys(&items("two")));

    let mut doc = Document::default();
    import(&mut doc, contents(&items("one")).import, false);
    let plan = import(&mut doc, contents(&items("two")).import, false);
    assert!(!plan.changes_anything());
}

#[test]
fn node_without_an_id_is_known_by_its_place() {
    let long = "x".repeat(5000);
    for nameless in [
        |item: Item, _: &str| item.without("Id"),
        |item: Item, _: &str| item.with("Id", " "),
        |item: Item, long: &str| item.with("Id", long),
    ] {
        let web = |name| nameless(ssh(name), &long);
        let items = |last: Vec<Item>| {
            let mut inner = vec![web("web"), web("web"), ssh("other")];
            inner.extend(last);
            vec![folder("a", inner), folder("b", vec![web("web")]), web("a")]
        };
        let before = keys(&items(vec![]));
        let mut unique = before.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), before.len());
        assert!(before.iter().all(|origin| origin.key.len() < 50));
        // Something new does not change the others.
        let after = keys(&items(vec![web("new")]));
        assert!(before.iter().all(|origin| after.contains(origin)));
    }
}

/// It comes with the next import, when somebody has corrected it.
#[test]
fn skipped_entry_keeps_its_number() {
    let twin = |id: &str| ssh("web").with("Id", id);
    for id in ["one", ""] {
        let bad = twin(id).with("Hostname", "a b");
        let before = keys(&[bad, twin(id)]);
        let after = keys(&[twin(id), twin(id)]);
        assert_eq!((before.len(), after.len()), (1, 2));
        assert!(before[0] == after[1]);
    }
}

/// Its name in the tree can be its address, but that is not what it is known by.
#[test]
fn corrected_address_of_a_nameless_entry_moves_nobody() {
    let nameless = |host: &str| ssh("").without("Id").with("Hostname", host);
    let second = nameless("192.0.2.2");
    // Without a good address both would be called alike.
    let third = nameless("Unnamed");
    let before = keys(&[nameless(" "), second.clone(), third.clone()]);
    let after = keys(&[nameless("192.0.2.2"), second, third]);
    assert_eq!((before.len(), after.len()), (2, 3));
    assert!(before[..] == after[1..]);

    let named = |name| keys(&[ssh(name).without("Id").with("Hostname", "192.0.2.2")]);
    assert!(named("") != named("192.0.2.2"));
}

#[test]
fn renamed_folder_comes_only_with_something_new() {
    let named = |name: &str, servers: &[&str]| {
        let servers = servers.iter().map(|server| ssh(server));
        contents(&[folder(name, servers.collect())]).import
    };
    let mut doc = Document::default();
    import(&mut doc, named("a", &["one"]), false);
    assert!(!import(&mut doc, named("b", &["one"]), false).changes_anything());
    let plan = import(&mut doc, named("b", &["one", "two"]), false);
    assert_eq!((plan.folders, plan.servers), (1, 1));
}

#[test]
fn names_do_not_run_together() {
    let place = |outer: &str, inner: &str| {
        let list = contents(&[folder(outer, vec![folder(inner, vec![])])]);
        node(&list, inner).origin.clone()
    };
    assert!(place("ab", "c") != place("a", "bc"));
    // The key tells no name.
    assert!(!place("ab", "c").key.contains("ab"));
}
