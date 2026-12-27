//! A server logs in with a password only if it has one in the end. Otherwise it would not
//! use the key of its folder.

use mrx_core::{AuthKind, Document, SecretSource};

use crate::common::{save_password, set_props};
use crate::file::{PLAIN, heir, import, list, prod, web, web_with};
use crate::look::{id, own};
use crate::refuse::with;

#[test]
fn password_that_comes_turns_it_on() {
    let mut doc = Document::default();
    let nodes = vec![
        prod(Some("one")),
        heir("heir", "prod"),
        web_with("own", None, "two"),
    ];
    import(&mut doc, PLAIN, list(nodes));
    for key in ["heir", "own"] {
        assert_eq!(own(&doc, key).auth, Some(AuthKind::Password));
    }
}

/// The folder came without passwords, and folders never get one later.
#[test]
fn folder_that_asks_does_not_turn_it_on() {
    let mut doc = Document::default();
    import(&mut doc, PLAIN, list(vec![prod(None)]));
    let nodes = vec![prod(Some("one")), heir("new", "prod")];
    import(&mut doc, PLAIN, list(nodes));
    assert_eq!(own(&doc, "new").auth, None);
    assert_eq!(own(&doc, "new").password, None);
}

#[test]
fn password_that_is_kept_away_does_not_turn_it_on() {
    let mut doc = Document::default();
    import(&mut doc, PLAIN, list(vec![prod(Some("one"))]));
    let folder = id(&doc, "prod");
    set_props(&mut doc, folder, |own| own.user = Some("else".to_owned()));
    save_password(&mut doc, folder, "of somebody");
    import(
        &mut doc,
        PLAIN,
        list(vec![prod(Some("one")), heir("new", "prod")]),
    );
    assert_eq!(own(&doc, "new").password, Some(SecretSource::Ask));
    assert_eq!(own(&doc, "new").auth, None);
}

/// As a server of the SSH config with `IdentityFile none`.
#[test]
fn choice_of_the_list_stays_without_a_password() {
    let mut doc = Document::default();
    let node = with(web("a", None), |node| {
        node.own.auth = Some(AuthKind::Password);
    });
    import(&mut doc, PLAIN, list(vec![node]));
    assert_eq!(own(&doc, "a").auth, Some(AuthKind::Password));
}
