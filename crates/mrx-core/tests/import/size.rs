//! The biggest file that is read stays far from a wait. The limit has much room: the tests
//! are not optimized, and the computer can be busy.

use std::rc::Rc;
use std::time::{Duration, Instant};

use mrx_core::{Command, Document, ImportNode, LoginChange, MAX_DEPTH, MAX_IMPORT_NODES, Secret};

use crate::common::save_password;
use crate::file::{FILL, dir, heir, import, list, prod, web, web_with};
use crate::look::id;

const NODES: usize = MAX_IMPORT_NODES;
const LIMIT: Duration = Duration::from_secs(10);

fn timed<T>(what: &str, work: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let result = work();
    let time = start.elapsed();
    println!("{what}: {time:?}");
    assert!(time < LIMIT, "{what} took {time:?}");
    result
}

/// Plans and does it, and then once more, when all is known.
fn twice(doc: &mut Document, name: &str, nodes: Vec<ImportNode>) {
    let count = nodes.len();
    let import = Rc::new(list(nodes));
    let options = FILL;
    for new in [true, false] {
        let plan = timed(name, || doc.plan_import(&import, options).ok().unwrap());
        assert_eq!(plan.changes_anything(), new);
        assert_eq!(plan.known == count, !new);
        let import = Rc::clone(&import);
        let command = Command::Import { import, options };
        timed(name, || doc.apply(command, LoginChange::Refuse).unwrap());
    }
}

#[test]
fn big_import_is_quick() {
    let key = |number: usize| format!("node-{number}");

    let wide = (0..NODES).map(|number| web_with(&key(number), None, "one"));
    twice(&mut Document::default(), "wide", wide.collect());

    // All in the deepest folder, and every one has to be corrected.
    let last = key(MAX_DEPTH - 2);
    let folders = || {
        let mut folders = vec![prod(Some("one"))];
        for level in 1..MAX_DEPTH - 1 {
            let parent = key(level - 1);
            let parent = if level == 1 { "prod" } else { &parent };
            folders.push(dir(&key(level), Some(parent)));
        }
        folders
    };
    let mut doc = Document::default();
    import(&mut doc, FILL, list(folders()));
    let deepest = id(&doc, &last);
    save_password(&mut doc, deepest, "not yours");
    let mut nodes = folders();
    nodes.extend((nodes.len()..NODES).map(|number| heir(&key(number), &last)));
    twice(&mut doc, "deep", nodes);
    let new = doc.tree.children(Some(deepest));
    assert_eq!(new.len(), NODES + 1 - MAX_DEPTH);
    assert!(doc.tree.resolve(new[0]).unwrap().password.value == Secret::Ask);

    let folders = (0..NODES / 2).flat_map(|number| {
        let folder = key(number);
        let server = web(&format!("web-{number}"), Some(&folder));
        [dir(&folder, None), server]
    });
    twice(&mut Document::default(), "many folders", folders.collect());

    // Each folder in the one before, and the password from the first.
    let mut chain = vec![prod(Some("one")), dir(&key(1), Some("prod"))];
    chain.extend((2..NODES / 2).map(|number| dir(&key(number), Some(&key(number - 1)))));
    let last = key(NODES / 2 - 1);
    chain.extend((NODES / 2..NODES).map(|number| heir(&key(number), &last)));
    let chain = list(chain);
    let plan = timed("chain", || Document::default().plan_import(&chain, FILL));
    assert_eq!(plan.ok().unwrap().too_deep.len(), NODES - MAX_DEPTH);
}
