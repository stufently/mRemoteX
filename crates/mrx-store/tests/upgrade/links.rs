//! A link with the name of the copy is no copy: a save would change what it leads to.

use std::fs;

use super::link::link;
use super::*;

#[test]
fn a_link_is_no_copy() {
    for ((old, document), name) in [(open_files(), TREE), (vault_files(), VAULT)] {
        for kind in ["soft", "hard", "outside", "to nothing"] {
            let dir = tempfile::tempdir().unwrap();
            let outside = tempfile::tempdir().unwrap();
            let theirs = outside.path().join("theirs");
            fs::write(&theirs, &old[name]).unwrap();
            for (name, content) in &old {
                fs::write(dir.path().join(name), content).unwrap();
            }
            let (file, copy) = (dir.path().join(name), dir.path().join(copy_of(name)));
            match kind {
                "soft" => link(&file, &copy),
                "hard" => fs::hard_link(&file, &copy).unwrap(),
                "outside" => link(&theirs, &copy),
                _ => link(&outside.path().join("gone"), &copy),
            }

            let context = format!("{name}, {kind}");
            let mut store = match mrx_store::open(dir.path(), home()).unwrap() {
                Opened::Ready(store, ..) => store,
                opened => unlock(opened).unwrap().0,
            };
            store
                .save(connections(&changed(&document)))
                .expect(&context);
            store.save(connections(&document)).expect(&context);
            assert!(!copy.is_symlink(), "{context}");
            assert!(fs::read(&copy).unwrap() == old[name], "{context}");
            assert!(fs::read(&file).unwrap() != old[name], "{context}");
            assert!(fs::read(&theirs).unwrap() == old[name], "{context}");
            // Only its name was changed.
            let aside = fs::read_dir(dir.path()).unwrap().filter(|entry| {
                let found = entry.as_ref().unwrap().file_name().into_string().unwrap();
                found.starts_with(&format!("{name}.outside-"))
            });
            assert_eq!(aside.count(), 1, "{context}");
        }
    }
}
