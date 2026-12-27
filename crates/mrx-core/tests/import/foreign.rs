//! A connection that nothing opens: only its password can be copied, so only that is compared.

use mrx_core::{ExpectedPassword, ImportNode, SecretKind, SecretSource};

use crate::common::{allow, secret};
use crate::file::{PLAIN, dir, expected, heir, origin, prod, rdp, web};
use crate::logins::{later, move_away};
use crate::look::{id, own, password};

/// Asks, but does not say so itself.
fn asks() -> ImportNode {
    let mut node = rdp(web("new", Some("prod")));
    node.own.password = None;
    node.own.port = None;
    node.own.user = None;
    node
}

#[test]
fn password_of_another_folder_stays_away() {
    let bare = || dir("prod", None);
    let (doc, plan) = later(bare, move_away, asks(), PLAIN);
    assert_eq!(own(&doc, "new").password, Some(SecretSource::Ask));
    assert!(plan.foreign_password.is_empty());

    let (doc, plan) = later(
        || prod(Some("one")),
        |doc| {
            let removed = secret(id(doc, "prod"), SecretKind::Password, None);
            allow(doc, removed);
            move_away(doc);
        },
        rdp(heir("new", "prod")),
        PLAIN,
    );
    assert_eq!(password(&doc, "new"), None);
    assert!(plan.foreign_password == [origin("new")]);
}

#[test]
fn password_of_its_folder_comes_and_nothing_else_is_written() {
    let mut new = asks();
    expected(&mut new).password = ExpectedPassword::Folder(origin("prod"));
    let (doc, _) = later(|| prod(Some("one")), move_away, new, PLAIN);
    assert_eq!(password(&doc, "new"), Some("one"));
    // The port and the user of the folder are others than expected.
    let own = own(&doc, "new");
    assert!(own.port.is_none() && own.user.is_none() && own.password.is_none());
}
