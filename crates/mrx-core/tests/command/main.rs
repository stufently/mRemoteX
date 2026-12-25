#[path = "../common/mod.rs"]
mod common;
mod errors;
mod logins;

use common::{folder, names, password_id, run, save_password, secret, server, set_props, text};
use mrx_core::{Command, Document, SecretKind, SecretSource};

#[test]
fn duplicate_copies_secrets_and_not_ids() {
    let mut doc = Document::default();
    let web = server(&mut doc, None, "web-01");
    server(&mut doc, None, "web-02");
    let old = save_password(&mut doc, web, "one");

    let copy = run(&mut doc, Command::Duplicate { id: web }).unwrap();
    assert_eq!(
        names(&doc.tree, None),
        ["web-01", "web-01 (copy)", "web-02"]
    );
    assert_eq!(doc.tree.children(None)[1], copy);
    let new = password_id(&doc, copy);
    assert_ne!(new, old);
    assert_eq!(password_id(&doc, web), old);
    assert_eq!(
        (text(&doc, old), text(&doc, new)),
        (Some("one"), Some("one"))
    );

    // The copy has a life of its own.
    save_password(&mut doc, copy, "two");
    assert_eq!(text(&doc, old), Some("one"));
}

#[test]
fn duplicate_copies_the_whole_branch() {
    let mut doc = Document::default();
    let prod = folder(&mut doc, None, "Prod");
    let eu = folder(&mut doc, Some(prod), "EU");
    let web = server(&mut doc, Some(eu), "web");
    server(&mut doc, Some(eu), "db");
    set_props(&mut doc, eu, |own| own.port = Some(2200));
    save_password(&mut doc, web, "one");
    run(&mut doc, secret(web, SecretKind::Passphrase, Some("two")));

    let copy = run(&mut doc, Command::Duplicate { id: prod }).unwrap();
    assert_eq!(names(&doc.tree, None), ["Prod", "Prod (copy)"]);
    assert_eq!(names(&doc.tree, Some(copy)), ["EU"]);
    let eu_copy = doc.tree.children(Some(copy))[0];
    assert_eq!(names(&doc.tree, Some(eu_copy)), ["web", "db"]);
    assert_eq!(doc.tree.get(eu_copy).unwrap().own.port, Some(2200));
    let web_copy = doc.tree.children(Some(eu_copy))[0];
    assert_ne!(web_copy, web);
    assert_eq!(text(&doc, password_id(&doc, web_copy)), Some("one"));
    assert_eq!(doc.secrets.iter().count(), 4);
}

#[test]
fn a_copy_of_a_missing_secret_asks() {
    let mut doc = Document::default();
    let web = server(&mut doc, None, "web");
    save_password(&mut doc, web, "one");
    doc.secrets = std::iter::empty().collect();
    let copy = Command::Duplicate { id: web };
    let copy = run_unchecked(&mut doc, copy);
    assert!(doc.tree.get(copy).unwrap().own.password == Some(SecretSource::Ask));
}

fn run_unchecked(doc: &mut Document, command: Command) -> mrx_core::NodeId {
    let created = doc.apply(command, mrx_core::LoginChange::Refuse);
    created.unwrap().unwrap()
}

#[test]
fn remove_takes_secrets_of_the_whole_branch() {
    let mut doc = Document::default();
    let prod = folder(&mut doc, None, "Prod");
    let eu = folder(&mut doc, Some(prod), "EU");
    let web = server(&mut doc, Some(eu), "web");
    let home = server(&mut doc, None, "home");
    for id in [prod, eu, web] {
        save_password(&mut doc, id, "gone");
        run(&mut doc, secret(id, SecretKind::Passphrase, Some("gone")));
    }
    let kept = save_password(&mut doc, home, "kept");

    run(&mut doc, Command::Remove { id: prod });
    assert_eq!(names(&doc.tree, None), ["home"]);
    for id in [prod, eu, web] {
        assert!(doc.tree.get(id).is_none());
    }
    assert_eq!(doc.secrets.iter().count(), 1);
    assert_eq!(text(&doc, kept), Some("kept"));
}

#[test]
fn new_password_gets_a_new_id() {
    let mut doc = Document::default();
    let web = server(&mut doc, None, "web");
    let old = save_password(&mut doc, web, "one");
    // The same text too: what is on the disk under an id never changes.
    let new = save_password(&mut doc, web, "one");
    assert_ne!(old, new);
    assert_eq!((text(&doc, old), text(&doc, new)), (None, Some("one")));
}

#[test]
fn a_secret_goes_when_its_setting_does() {
    let mut doc = Document::default();
    let web = server(&mut doc, None, "web");
    save_password(&mut doc, web, "one");
    set_props(&mut doc, web, |own| own.password = Some(SecretSource::Ask));
    save_password(&mut doc, web, "two");
    set_props(&mut doc, web, |own| own.password = None);
    save_password(&mut doc, web, "three");
    run(&mut doc, secret(web, SecretKind::Password, None));
    assert!(doc.tree.get(web).unwrap().own.password.is_none());
    assert_eq!(doc.secrets.iter().count(), 0);
}

#[test]
fn names_and_hosts_are_cleaned() {
    let mut doc = Document::default();
    let web = server(&mut doc, None, "web");
    let name = String::from(" web\t01\n");
    run(&mut doc, Command::Rename { id: web, name });
    assert_eq!(names(&doc.tree, None), ["web 01"]);
    run(&mut doc, common::set_host(web, " [2001:db8::1]\n"));
    assert_eq!(common::host(&doc, web), "2001:db8::1");
}
