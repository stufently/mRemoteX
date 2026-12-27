//! A server has a password and a key, and logs in with one of them. The other one stays here.

use mrx_core::{AuthKind, Document, NodeId, SecretKind};

use super::{asks, asks_nothing};
use crate::common::{
    folder, run, save_password, secret, server, set_host, set_props, use_key, with_props,
};

/// In a folder with a password: one server for each way, and both have everything saved.
struct Both {
    doc: Document,
    prod: NodeId,
    typed: NodeId,
    keyed: NodeId,
}

fn both() -> Both {
    let mut doc = Document::default();
    let prod = folder(&mut doc, None, "Prod");
    save_password(&mut doc, prod, "folder");
    let [typed, keyed] = ["typed", "keyed"].map(|name| {
        let id = server(&mut doc, Some(prod), name);
        save_password(&mut doc, id, "own");
        use_key(&mut doc, id, "own.key");
        run(&mut doc, secret(id, SecretKind::Passphrase, Some("one")));
        id
    });
    set_props(&mut doc, typed, |own| own.auth = Some(AuthKind::Password));
    Both {
        doc,
        prod,
        typed,
        keyed,
    }
}

#[test]
fn what_the_login_does_not_use_asks_nothing() {
    let Both {
        doc, typed, keyed, ..
    } = both();
    let other_key = |id| {
        with_props(&doc, id, |own| {
            own.key_files = Some(vec!["b.key".into()]);
        })
    };
    asks_nothing(&doc, other_key(typed));
    asks_nothing(&doc, secret(typed, SecretKind::Passphrase, None));
    asks(&doc, || secret(typed, SecretKind::Password, None), &[typed]);

    // Without its own password it would get the one of the folder.
    asks_nothing(&doc, secret(keyed, SecretKind::Password, None));
    asks(&doc, || other_key(keyed), &[keyed]);
    // The login tries all of them.
    let one_more = || {
        with_props(&doc, keyed, |own| {
            own.key_files = Some(vec!["own.key".into(), "b.key".into()]);
        })
    };
    asks(&doc, one_more, &[keyed]);
    asks(
        &doc,
        || secret(keyed, SecretKind::Passphrase, None),
        &[keyed],
    );
}

#[test]
fn neither_way_goes_to_another_address_port_or_user() {
    let Both {
        doc, typed, keyed, ..
    } = both();
    for id in [typed, keyed] {
        asks(&doc, || set_host(id, "other.example"), &[id]);
        asks(
            &doc,
            || with_props(&doc, id, |own| own.port = Some(23)),
            &[id],
        );
        let user = || with_props(&doc, id, |own| own.user = Some("root".into()));
        asks(&doc, user, &[id]);
    }
}

/// Changes that asked nothing must not open a way around the question.
#[test]
fn a_change_of_the_way_always_asks() {
    let Both {
        mut doc,
        typed,
        keyed,
        ..
    } = both();
    let command = with_props(&doc, typed, |own| {
        own.key_files = Some(vec!["b.key".into()]);
    });
    run(&mut doc, command);
    let with_key = || with_props(&doc, typed, |own| own.auth = Some(AuthKind::KeyFile));
    asks(&doc, with_key, &[typed]);

    run(&mut doc, secret(keyed, SecretKind::Password, None));
    // Without a key it cannot log in at all, so the address may change.
    let command = with_props(&doc, keyed, |own| own.key_files = Some(Vec::new()));
    run(&mut doc, command);
    run(&mut doc, set_host(keyed, "other.example"));
    let with_password = || with_props(&doc, keyed, |own| own.auth = None);
    asks(&doc, with_password, &[keyed]);
}

/// The question names only the servers for which something changes.
#[test]
fn a_key_for_a_folder_asks_only_for_those_that_take_it() {
    let Both { mut doc, prod, .. } = both();
    // Its password was saved without a word about the way, so it takes the key.
    let later = server(&mut doc, Some(prod), "later");
    save_password(&mut doc, later, "later");
    // As after an import with passwords.
    let imported = server(&mut doc, Some(prod), "imported");
    save_password(&mut doc, imported, "imported");
    set_props(&mut doc, imported, |own| {
        own.auth = Some(AuthKind::Password)
    });
    let asking = server(&mut doc, Some(prod), "asking");
    let key = || {
        with_props(&doc, prod, |own| {
            own.auth = Some(AuthKind::KeyFile);
            own.key_files = Some(vec!["prod.key".into()]);
        })
    };
    asks(&doc, key, &[later, asking]);
}
