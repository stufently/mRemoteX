//! What a field or a button changes, and the rules for the list of keys.

use std::collections::HashSet;
use std::path::PathBuf;

use mrx_core::{AuthKind, Props};

/// One change of a node. It works on the node as it is when the change is made.
pub enum Change {
    Name(String),
    Host(String),
    Description(String),
    Own(Box<dyn Fn(&mut Props)>),
}

impl Change {
    pub fn own(change: impl Fn(&mut Props) + 'static) -> Self {
        Self::Own(Box::new(change))
    }
}

// A passphrase opens the key that it was saved for, the first one, so it goes with that key.

/// This key takes the place of the first one. The others stay.
pub fn first_key(path: PathBuf) -> Change {
    Change::own(move |own| put_first(own, &path))
}

/// The same, and from now on the login is with the keys.
pub fn login_with_key(path: PathBuf) -> Change {
    Change::own(move |own| {
        put_first(own, &path);
        own.auth = Some(AuthKind::KeyFile);
    })
}

fn put_first(own: &mut Props, path: &PathBuf) {
    let old = own.key_files.take().unwrap_or_default();
    if old.first() != Some(path) {
        own.passphrase = None;
    }
    let others = other_keys(&old).into_iter().filter(|other| *other != path);
    own.key_files = Some(std::iter::once(path).chain(others).cloned().collect());
}

/// The next key becomes the first one. Without any the node inherits again.
pub fn remove_key(path: PathBuf) -> Change {
    Change::own(move |own| {
        let old = own.key_files.as_deref().unwrap_or_default();
        if !old.contains(&path) {
            return;
        }
        let is_first = old.first() == Some(&path);
        let left: Vec<_> = old.iter().filter(|key| **key != path).cloned().collect();
        if is_first {
            own.passphrase = None;
        }
        own.key_files = (!left.is_empty()).then_some(left);
    })
}

pub fn inherit_keys() -> Change {
    Change::own(|own| (own.key_files, own.passphrase) = (None, None))
}

/// The keys after the first one, each once: a list out of a file can repeat them.
pub fn other_keys(keys: &[PathBuf]) -> Vec<&PathBuf> {
    let mut seen = HashSet::new();
    let unique = keys.iter().filter(|key| seen.insert(*key));
    unique.skip(1).collect()
}

#[cfg(test)]
mod tests {
    use mrx_core::SecretSource;

    use super::*;

    fn keys(names: &str) -> Vec<PathBuf> {
        names.split_whitespace().map(PathBuf::from).collect()
    }

    /// The keys after the change, and whether the passphrase is still there.
    fn after(old: Option<&str>, change: &Change) -> (Option<Vec<PathBuf>>, bool) {
        let mut own = Props {
            key_files: old.map(keys),
            passphrase: Some(SecretSource::Ask),
            ..Default::default()
        };
        let Change::Own(change) = change else {
            panic!("another change");
        };
        change(&mut own);
        (own.key_files, own.passphrase.is_some())
    }

    #[test]
    fn a_new_first_key_keeps_the_others() {
        for (old, new, stays) in [
            (Some("a b c"), "x b c", false),
            (Some("a x c"), "x c", false),
            (Some("x b"), "x b", true),
            (Some("a a b"), "x b", false),
            (Some(""), "x", false),
            (None, "x", false),
        ] {
            let result = after(old, &first_key("x".into()));
            assert_eq!(result, (Some(keys(new)), stays), "{old:?}");
        }
    }

    #[test]
    fn a_removed_key_leaves_the_others() {
        for (old, new, stays) in [
            (Some("x b c"), Some("b c"), false),
            (Some("a x c"), Some("a c"), true),
            (Some("a b x"), Some("a b"), true),
            (Some("x x b"), Some("b"), false),
            (Some("x"), None, false),
            // It has gone meanwhile. An empty list is no key, whatever the folder says.
            (Some("a b"), Some("a b"), true),
            (Some(""), Some(""), true),
            (None, None, true),
        ] {
            let result = after(old, &remove_key("x".into()));
            assert_eq!(result, (new.map(keys), stays), "{old:?}");
        }
    }

    /// The window reads the list for every frame.
    #[test]
    fn a_long_list_is_read_at_once() {
        let names = (0..20_000).map(|number| PathBuf::from(number.to_string()));
        let list: Vec<_> = names.clone().chain(names).collect();
        let start = std::time::Instant::now();
        let others = other_keys(&list);
        assert!(others.into_iter().eq(&list[1..20_000]));
        let time = start.elapsed();
        assert!(time < std::time::Duration::from_secs(5), "{time:?}");
    }

    #[test]
    fn inheriting_gives_up_every_key() {
        for old in [Some("a b"), Some(""), None] {
            assert_eq!(after(old, &inherit_keys()), (None, false), "{old:?}");
        }
    }
}
