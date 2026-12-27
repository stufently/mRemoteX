//! Where new nodes find no place of their own.

use mrx_core::{Document, ImportNode, MAX_DEPTH};

use crate::common::{folder, move_to, names, run};
use crate::file::{PLAIN, dir, import, list, origin, web};
use crate::look::{find, id};

/// Folders 1 to `levels`, one in the other.
fn chain(levels: usize) -> Vec<ImportNode> {
    let folder = |level: usize| {
        let parent = (level > 1).then(|| (level - 1).to_string());
        dir(&level.to_string(), parent.as_deref())
    };
    (1..=levels).map(folder).collect()
}

#[test]
fn too_deep_branch_is_left_out() {
    let mut nodes = chain(MAX_DEPTH + 2);
    nodes.push(web("last", Some("31")));
    nodes.push(web("below", Some("32")));
    nodes.push(web("top", None));
    let mut doc = Document::default();
    let plan = import(&mut doc, PLAIN, list(nodes));
    assert_eq!((plan.folders, plan.servers), (MAX_DEPTH, 2));
    let left_out = ["33", "34", "below"].map(origin);
    assert!(plan.too_deep == left_out);
    assert_eq!(names(&doc.tree, Some(id(&doc, "31"))), ["32", "last"]);

    // A folder with nothing but such nodes is empty.
    let mut nodes = chain(MAX_DEPTH);
    nodes.push(web("below", Some("32")));
    let mut asked = list(nodes);
    asked.skip_empty_folders = true;
    let plan = import(&mut Document::default(), PLAIN, asked);
    assert!(!plan.changes_anything());
    assert!(plan.too_deep == [origin("below")]);
}

#[test]
fn depth_counts_where_the_folder_is_now() {
    let mut doc = Document::default();
    import(&mut doc, PLAIN, list(vec![dir("a", None)]));
    let mut parent = None;
    for level in 1..MAX_DEPTH {
        parent = Some(folder(&mut doc, parent, &level.to_string()));
    }
    let moved = move_to(id(&doc, "a"), parent);
    run(&mut doc, moved);
    let nodes = vec![dir("a", None), web("in", Some("a")), web("out", None)];
    let plan = import(&mut doc, PLAIN, list(nodes));
    assert!(plan.too_deep == [origin("in")]);
    assert!(find(&doc, "in").is_none() && find(&doc, "out").is_some());
}

#[test]
fn known_node_in_a_branch_too_deep_still_takes_new_ones() {
    let mut nodes = chain(MAX_DEPTH);
    nodes.push(dir("moved", Some("32")));
    nodes.push(web("web", Some("moved")));
    let mut doc = Document::default();
    import(&mut doc, PLAIN, list(vec![dir("moved", None)]));
    let plan = import(&mut doc, PLAIN, list(nodes));
    assert!(plan.too_deep.is_empty());
    assert_eq!(names(&doc.tree, Some(id(&doc, "moved"))), ["web"]);
}

#[test]
fn folder_that_was_a_server_puts_its_nodes_next_to_it() {
    let mut doc = Document::default();
    let nodes = vec![dir("a", None), web("x", Some("a"))];
    import(&mut doc, PLAIN, list(nodes));
    let nodes = vec![
        dir("a", None),
        dir("x", Some("a")),
        dir("sub", Some("x")),
        web("web", Some("x")),
    ];
    import(&mut doc, PLAIN, list(nodes));
    assert_eq!(names(&doc.tree, Some(id(&doc, "a"))), ["x", "sub", "web"]);
}
