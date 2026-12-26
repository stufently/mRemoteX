//! The password or key comes from a folder.

use mrx_core::{Command, Document, SecretKind};

use super::{asks, asks_nothing};
use crate::common::{
    allow, folder, move_to, run, save_password, secret, server, use_key, with_props,
};

#[test]
fn an_inherited_password_is_not_used_without_a_question() {
    let mut doc = Document::default();
    let prod = folder(&mut doc, None, "Prod");
    let eu = folder(&mut doc, Some(prod), "EU");
    save_password(&mut doc, prod, "folder");
    let web = server(&mut doc, Some(eu), "web");
    let outside = server(&mut doc, None, "outside");
    // A new password was typed a moment ago: this asks nothing.
    save_password(&mut doc, eu, "nearer");
    save_password(&mut doc, web, "own");

    asks(&doc, || move_to(outside, Some(prod)), &[outside]);
    asks(&doc, || secret(web, SecretKind::Password, None), &[web]);
    asks(
        &doc,
        || with_props(&doc, web, |own| own.password = None),
        &[web],
    );
    run(&mut doc, secret(eu, SecretKind::Password, None));
    // Now web takes the password of Prod.
    allow(&mut doc, secret(web, SecretKind::Password, None));
    let moved = Command::Move {
        id: eu,
        parent: None,
        index: 0,
    };
    // Outside of Prod nothing is saved for web: the window asks for a password anyway.
    asks_nothing(&doc, moved);
    // A new server and a copy take what their folder gives.
    server(&mut doc, Some(prod), "new");
    run(&mut doc, Command::Duplicate { id: eu });
}

#[test]
fn a_key_with_another_passphrase_asks() {
    let mut doc = Document::default();
    let prod = folder(&mut doc, None, "Prod");
    use_key(&mut doc, prod, "prod.key");
    run(&mut doc, secret(prod, SecretKind::Passphrase, Some("one")));
    let web = server(&mut doc, Some(prod), "web");
    asks(&doc, || secret(prod, SecretKind::Passphrase, None), &[web]);
    asks(
        &doc,
        || {
            with_props(&doc, web, |own| {
                own.key_files = Some(vec!["prod.key".into()]);
            })
        },
        &[web],
    );
    // No key is left to log in with.
    asks_nothing(
        &doc,
        with_props(&doc, web, |own| own.key_files = Some(Vec::new())),
    );
}
