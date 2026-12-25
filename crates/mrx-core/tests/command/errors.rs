//! Every error leaves the document as it was: `refused` checks this.

use mrx_core::{Command, CommandError, Document, LoginChange, NodeId, SecretKind, SecretSource};

use crate::common::{
    folder, move_to, password_id, refused, run, save_password, secret, server, set_host, set_props,
    text, with_props,
};

fn add_server(parent: Option<NodeId>, name: &str, host: &str) -> Command {
    Command::AddServer {
        parent,
        name: name.to_owned(),
        host: host.to_owned(),
    }
}

#[test]
fn failed_command_changes_nothing() {
    let mut doc = Document::default();
    let prod = folder(&mut doc, None, "Prod");
    let web = server(&mut doc, Some(prod), "web");
    let db = server(&mut doc, Some(prod), "db");
    let gone = server(&mut doc, None, "gone");
    run(&mut doc, Command::Remove { id: gone });
    let web_password = save_password(&mut doc, web, "one");
    save_password(&mut doc, db, "two");

    let foreign = Some(SecretSource::Saved(web_password));
    let foreign_password = with_props(&doc, db, |own| own.password = foreign);
    let other_kind = with_props(&doc, web, |own| own.passphrase = foreign);
    let port = with_props(&doc, web, |own| own.port = Some(0));
    let changed_port = with_props(&doc, web, |own| own.port = Some(23));
    let of_gone = |own| Command::SetProps {
        id: gone,
        props: own,
    };
    let name = |text: &str| text.to_owned();

    use CommandError::*;
    for (command, expected) in [
        (
            Command::Rename {
                id: gone,
                name: name("x"),
            },
            NoSuchNode,
        ),
        (Command::Remove { id: gone }, NoSuchNode),
        (Command::Duplicate { id: gone }, NoSuchNode),
        (move_to(gone, None), NoSuchNode),
        (move_to(web, Some(gone)), NoSuchNode),
        (set_host(gone, "x"), NoSuchNode),
        (set_host(prod, "x"), NoSuchNode),
        (of_gone(Default::default()), NoSuchNode),
        (secret(gone, SecretKind::Password, Some("x")), NoSuchNode),
        (add_server(Some(gone), "x", "x"), NoSuchNode),
        (
            Command::Rename {
                id: web,
                name: name(" \n"),
            },
            EmptyName,
        ),
        (
            Command::AddFolder {
                parent: None,
                name: name(""),
            },
            EmptyName,
        ),
        (add_server(None, "", "x"), EmptyName),
        (add_server(None, "x", ""), BadHost),
        (set_host(web, "a b"), BadHost),
        (set_host(web, "a\u{1b}b"), BadHost),
        (set_host(web, "web:22"), BadHost),
        (set_host(web, "root@web"), BadHost),
        (set_host(web, "fe80::1%eth0/x"), BadHost),
        (port, BadPort),
        (add_server(Some(web), "x", "x"), ParentIsServer),
        (move_to(prod, Some(prod)), IntoItself),
        (move_to(db, Some(web)), ParentIsServer),
        (foreign_password, UnknownSecret),
        (other_kind, UnknownSecret),
        (changed_port, LoginChanges(vec![web])),
    ] {
        assert_eq!(refused(&mut doc, command), expected);
    }
}

#[test]
fn folder_cannot_move_into_its_child() {
    let mut doc = Document::default();
    let prod = folder(&mut doc, None, "Prod");
    let eu = folder(&mut doc, Some(prod), "EU");
    let inner = folder(&mut doc, Some(eu), "Inner");
    for target in [prod, eu, inner] {
        // First without the check of the logins, which never ends in a tree with a loop.
        let moved = doc.apply(move_to(prod, Some(target)), LoginChange::Allow);
        assert_eq!(moved, Err(CommandError::IntoItself));
        let moved = refused(&mut doc, move_to(prod, Some(target)));
        assert_eq!(moved, CommandError::IntoItself);
    }
}

#[test]
fn password_with_a_line_break_is_refused() {
    let mut doc = Document::default();
    let web = server(&mut doc, None, "web");
    save_password(&mut doc, web, "one");
    let long = "x".repeat(4097);
    let wide = "щ".repeat(2049);
    for value in [
        "a\nb",
        "a\rb",
        "a\tb",
        "a\u{85}b",
        "a\u{2028}b",
        "a\u{2029}b",
        "one\n",
        &long,
        &wide,
    ] {
        for kind in [SecretKind::Password, SecretKind::Passphrase] {
            let error = refused(&mut doc, secret(web, kind, Some(value)));
            assert_eq!(error, CommandError::BadPassword);
        }
    }
    let longest = "x".repeat(4096);
    let saved = save_password(&mut doc, web, &longest);
    assert_eq!(text(&doc, saved), Some(longest.as_str()));
}

#[test]
fn errors_have_no_names_and_no_values() {
    let mut doc = Document::default();
    let web = server(&mut doc, None, "web");
    let value = "hunter2\n";
    for command in [
        secret(web, SecretKind::Password, Some(value)),
        set_host(web, "hunter2 x"),
    ] {
        let error = refused(&mut doc, command);
        assert!(!format!("{error} {error:?}").contains("hunter2"));
    }
}

#[test]
fn own_saved_password_stays_when_other_settings_change() {
    let mut doc = Document::default();
    let web = server(&mut doc, None, "web");
    let saved = save_password(&mut doc, web, "one");
    set_props(&mut doc, web, |own| own.keepalive_secs = Some(5));
    assert_eq!(password_id(&doc, web), saved);
    assert_eq!(text(&doc, saved), Some("one"));
}
