//! A new server logs in as in the file, whatever has happened to its folder since.

use mrx_core::{
    AuthKind, Document, Expect, ExpectedPassword, ImportNode, ImportOptions, ImportPlan,
    SecretKind, SecretSource, Source,
};

use crate::common::{allow, folder, move_to, save_password, secret, server, set_props, use_key};
use crate::file::{PLAIN, dir, expected, heir, import, list, origin, prod, web, web_with};
use crate::look::{id, login, own, password, resolved};

pub fn user(name: &str) -> Option<String> {
    Some(name.to_owned())
}

/// Imports the folder, lets somebody change it and imports it again with a new node.
pub fn later(
    folder: impl Fn() -> ImportNode,
    change: impl FnOnce(&mut Document),
    new: ImportNode,
    options: ImportOptions,
) -> (Document, ImportPlan) {
    let mut doc = Document::default();
    import(&mut doc, options, list(vec![folder()]));
    change(&mut doc);
    let plan = import(&mut doc, options, list(vec![folder(), new]));
    (doc, plan)
}

/// Puts the folder into another one with a saved password.
pub fn move_away(doc: &mut Document) {
    let other = folder(doc, None, "Other");
    save_password(doc, other, "not yours");
    let moved = move_to(id(doc, "prod"), Some(other));
    allow(doc, moved);
}

#[test]
fn nothing_is_written_without_a_change() {
    let (doc, plan) = later(|| prod(Some("one")), |_| (), heir("new", "prod"), PLAIN);
    assert!(*own(&doc, "new") == heir("new", "prod").own);
    assert_eq!(login(&doc, "new"), (2222, user("admin"), Some("one")));
    assert!(plan.foreign_password.is_empty());

    let new = || web_with("new", Some("prod"), "two");
    let (doc, _) = later(|| prod(None), |_| (), new(), PLAIN);
    let mut own = own(&doc, "new").clone();
    own.password = None;
    assert!(own == new().own);
}

#[test]
fn folder_under_another_password_makes_it_ask() {
    // The file has no password at all.
    let bare = || dir("prod", None);
    let mut new = web("new", Some("prod"));
    new.own.password = None;
    let (doc, plan) = later(bare, move_away, new, PLAIN);
    assert_eq!(own(&doc, "new").password, Some(SecretSource::Ask));
    assert_eq!(login(&doc, "new"), (22, user("root"), None));
    assert!(plan.foreign_password.is_empty());

    // The file has one, but somebody has removed it from the folder.
    let change = |doc: &mut Document| {
        let removed = secret(id(doc, "prod"), SecretKind::Password, None);
        allow(doc, removed);
        move_away(doc);
    };
    let (doc, plan) = later(|| prod(Some("one")), change, heir("new", "prod"), PLAIN);
    assert_eq!(login(&doc, "new"), (2222, user("admin"), None));
    assert!(plan.foreign_password == [origin("new")]);
}

#[test]
fn folder_in_between_with_a_password_makes_it_ask() {
    let mut doc = Document::default();
    let nodes = || vec![prod(Some("one")), dir("eu", Some("prod"))];
    import(&mut doc, PLAIN, list(nodes()));
    let eu = id(&doc, "eu");
    save_password(&mut doc, eu, "not yours");
    let mut nodes = nodes();
    nodes.push(heir("new", "eu"));
    let plan = import(&mut doc, PLAIN, list(nodes));
    assert_eq!(password(&doc, "new"), None);
    assert!(plan.foreign_password == [origin("new")]);
}

#[test]
fn unread_password_does_not_become_the_one_of_a_folder() {
    let mut new = web("new", Some("prod"));
    new.own.password = None;
    expected(&mut new).password = ExpectedPassword::Own;
    let (doc, _) = later(|| prod(Some("one")), |_| (), new, PLAIN);
    assert_eq!(password(&doc, "new"), None);
}

#[test]
fn newer_password_of_the_same_folder_counts() {
    let change = |doc: &mut Document| {
        let prod = id(doc, "prod");
        save_password(doc, prod, "newer");
    };
    let (doc, plan) = later(|| prod(Some("one")), change, heir("new", "prod"), PLAIN);
    assert_eq!(password(&doc, "new"), Some("newer"));
    assert!(plan.foreign_password.is_empty());
    assert!(own(&doc, "new").password.is_none());
}

#[test]
fn own_password_does_not_go_to_another_port_or_user() {
    let mut new = web_with("new", Some("prod"), "two");
    new.own.port = None;
    expected(&mut new).port = Expect::Exactly(2222);
    let change = |doc: &mut Document| {
        let prod = id(doc, "prod");
        set_props(doc, prod, |own| own.port = Some(2022));
    };
    let (doc, _) = later(|| prod(None), change, new, PLAIN);
    assert_eq!(login(&doc, "new"), (2222, user("root"), Some("two")));
    assert_eq!(own(&doc, "new").port, Some(2222));

    let mut new = web_with("new", Some("prod"), "two");
    new.own.user = None;
    expected(&mut new).user = Expect::Exactly(None);
    let change = |doc: &mut Document| {
        let prod = id(doc, "prod");
        set_props(doc, prod, |own| own.user = Some("somebody".to_owned()));
    };
    let (doc, _) = later(|| dir("prod", None), change, new, PLAIN);
    assert_eq!(login(&doc, "new"), (22, None, Some("two")));
    assert_eq!(own(&doc, "new").user, user(""));
}

#[test]
fn host_without_a_port_stays_on_22() {
    // As a server of ~/.ssh/config: the user and the keys of the folder count.
    let mut new = web("new", Some("prod"));
    new.own = Default::default();
    expected(&mut new).user = Expect::FromFolder;
    let change = |doc: &mut Document| {
        let folder = id(doc, "prod");
        use_key(doc, folder, "id_new");
        set_props(doc, folder, |own| {
            own.port = Some(2200);
            own.user = Some("chosen".to_owned());
        });
    };
    let (doc, _) = later(|| dir("prod", None), change, new, PLAIN);
    let settings = resolved(&doc, "new");
    assert_eq!((settings.port.value, settings.port.from), (22, Source::Own));
    assert_eq!(settings.user.value, user("chosen"));
    assert_eq!(settings.auth.value, AuthKind::KeyFile);
    assert_eq!(settings.key_files.value.len(), 1);
}

#[test]
fn port_that_the_folder_did_not_get_is_written() {
    // At the first import nobody inherited it, so the folder came without.
    let without = || {
        let mut folder = prod(Some("one"));
        folder.own.port = None;
        folder
    };
    let mut doc = Document::default();
    import(&mut doc, PLAIN, list(vec![without()]));
    let nodes = vec![prod(Some("one")), heir("new", "prod")];
    import(&mut doc, PLAIN, list(nodes));
    assert_eq!(login(&doc, "new"), (2222, user("admin"), Some("one")));
    assert_eq!(own(&doc, "prod").port, None);
}

#[test]
fn new_top_server_ignores_the_rest_of_the_tree() {
    let mut doc = Document::default();
    server(&mut doc, None, "mine");
    import(&mut doc, PLAIN, list(vec![web("new", None)]));
    assert!(*own(&doc, "new") == web("new", None).own);
}
