//! A saved password or a key never goes to another login without a question.

use mrx_core::{
    AuthKind, Command, CommandError, Document, LoginChange, NodeId, SecretKind, SecretSource,
};

use crate::common::{
    allow, folder, move_to, refused, run, save_password, secret, server, set_host, set_props,
    use_key, with_props,
};

/// Asked first, nothing changed; then the same command is allowed.
fn asks(doc: &Document, command: impl Fn() -> Command, servers: &[NodeId]) {
    let mut doc = doc.clone();
    let error = refused(&mut doc, command());
    assert_eq!(error, CommandError::LoginChanges(servers.to_vec()));
    allow(&mut doc, command());
}

fn asks_nothing(doc: &Document, command: Command) {
    run(&mut doc.clone(), command);
}

#[test]
fn saved_password_does_not_move_to_another_port() {
    // Both folders give the same user, but the ports are 22 and 2222.
    let mut doc = Document::default();
    let one = folder(&mut doc, None, "one");
    let other_port = folder(&mut doc, None, "other");
    for (id, port) in [(one, 22), (other_port, 2222)] {
        set_props(&mut doc, id, |own| {
            own.user = Some("admin".into());
            own.port = Some(port);
        });
    }
    let web = server(&mut doc, Some(one), "web");
    save_password(&mut doc, web, "one");

    let before = doc.clone();
    assert_eq!(
        doc.apply(move_to(web, Some(other_port)), LoginChange::Refuse),
        Err(CommandError::LoginChanges(vec![web]))
    );
    assert!(before == doc);
    assert!(
        doc.apply(move_to(web, Some(other_port)), LoginChange::Allow)
            .is_ok()
    );
    assert_eq!(doc.tree.get(web).unwrap().parent, Some(other_port));
}

#[test]
fn a_moved_folder_asks_for_the_servers_inside() {
    let mut doc = Document::default();
    let old = folder(&mut doc, None, "old");
    let other_port = folder(&mut doc, None, "port");
    let other_user = folder(&mut doc, None, "user");
    let same = folder(&mut doc, None, "same");
    for (id, user, port) in [
        (old, "admin", 22),
        (other_port, "admin", 2222),
        (other_user, "root", 22),
        (same, "admin", 22),
    ] {
        set_props(&mut doc, id, |own| {
            own.user = Some(user.into());
            own.port = Some(port);
        });
    }
    let moved = folder(&mut doc, Some(old), "moved");
    let inner = folder(&mut doc, Some(moved), "inner");
    let web = server(&mut doc, Some(inner), "web");
    save_password(&mut doc, web, "one");
    let keyed = server(&mut doc, Some(moved), "keyed");
    use_key(&mut doc, keyed, "own.key");
    run(&mut doc, secret(keyed, SecretKind::Passphrase, Some("two")));
    server(&mut doc, Some(moved), "asking");
    // Nothing of its login is inherited.
    let own = server(&mut doc, Some(moved), "own");
    set_props(&mut doc, own, |own| {
        own.user = Some("me".into());
        own.port = Some(23);
    });
    save_password(&mut doc, own, "three");

    asks(&doc, || move_to(moved, Some(other_port)), &[web, keyed]);
    asks(&doc, || move_to(moved, Some(other_user)), &[web, keyed]);
    asks_nothing(&doc, move_to(moved, Some(same)));
}

#[test]
fn one_rule_for_every_command() {
    let mut doc = Document::default();
    let prod = folder(&mut doc, None, "Prod");
    let web = server(&mut doc, Some(prod), "web");
    let asking = server(&mut doc, Some(prod), "asking");
    let keyed = server(&mut doc, Some(prod), "keyed");
    save_password(&mut doc, web, "one");
    use_key(&mut doc, keyed, "own.key");

    // The settings of a server.
    asks(&doc, || set_host(web, "other.example"), &[web]);
    asks(&doc, || set_host(keyed, "other.example"), &[keyed]);
    asks(
        &doc,
        || with_props(&doc, web, |own| own.port = Some(23)),
        &[web],
    );
    asks(
        &doc,
        || with_props(&doc, web, |own| own.user = Some("root".into())),
        &[web],
    );
    asks(
        &doc,
        || {
            with_props(&doc, keyed, |own| {
                own.key_files = Some(vec!["b.key".into()])
            })
        },
        &[keyed],
    );
    asks(
        &doc,
        || {
            with_props(&doc, asking, |own| {
                own.auth = Some(AuthKind::KeyFile);
                own.key_files = Some(vec!["b.key".into()]);
            })
        },
        &[asking],
    );

    // The settings of a folder: only the servers that would log in by themselves.
    asks(
        &doc,
        || with_props(&doc, prod, |own| own.port = Some(23)),
        &[web, keyed],
    );
    asks(
        &doc,
        || with_props(&doc, prod, |own| own.user = Some("root".into())),
        &[web, keyed],
    );

    // Nothing saved, or nothing that changes the login: no question.
    asks_nothing(&doc, set_host(asking, "other.example"));
    asks_nothing(&doc, set_host(web, "web.example"));
    asks_nothing(
        &doc,
        with_props(&doc, asking, |own| own.user = Some("root".into())),
    );
    asks_nothing(
        &doc,
        with_props(&doc, web, |own| own.password = Some(SecretSource::Ask)),
    );
    asks_nothing(&doc, with_props(&doc, web, |own| own.port = Some(22)));
    asks_nothing(
        &doc,
        with_props(&doc, prod, |own| {
            own.login_command = Some("tmux".into());
            own.keepalive_secs = Some(5);
        }),
    );
    asks_nothing(&doc, move_to(web, None));
    asks_nothing(&doc, Command::Remove { id: prod });
}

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
