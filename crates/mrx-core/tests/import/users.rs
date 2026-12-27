//! The password of a folder is for the user of that folder.

use mrx_core::{Document, SecretSource};

use crate::common::{save_password, set_props};
use crate::file::{PLAIN, heir, origin, prod};
use crate::logins::{later, user};
use crate::look::{id, login, own};

fn change_user(doc: &mut Document) {
    let prod = id(doc, "prod");
    set_props(doc, prod, |own| own.user = user("somebody"));
}

fn change_both(doc: &mut Document) {
    change_user(doc);
    let prod = id(doc, "prod");
    save_password(doc, prod, "of somebody");
}

#[test]
fn password_of_another_user_stays_away() {
    let (doc, plan) = later(
        || prod(Some("one")),
        change_both,
        heir("new", "prod"),
        PLAIN,
    );
    assert_eq!(login(&doc, "new"), (2222, user("admin"), None));
    assert_eq!(own(&doc, "new").password, Some(SecretSource::Ask));
    assert!(plan.foreign_password == [origin("new")]);
}

#[test]
fn password_that_the_folder_gets_later_stays_away_too() {
    let (mut doc, plan) = later(|| prod(None), change_user, heir("new", "prod"), PLAIN);
    assert!(plan.foreign_password == [origin("new")]);
    let prod = id(&doc, "prod");
    save_password(&mut doc, prod, "of somebody");
    assert_eq!(login(&doc, "new"), (2222, user("admin"), None));
}

#[test]
fn own_user_of_the_file_takes_the_password_of_the_folder() {
    let mut new = heir("new", "prod");
    new.own.user = user("admin");
    let (doc, plan) = later(|| prod(Some("one")), change_both, new, PLAIN);
    let expected = (2222, user("admin"), Some("of somebody"));
    assert_eq!(login(&doc, "new"), expected);
    assert!(plan.foreign_password.is_empty());
}
