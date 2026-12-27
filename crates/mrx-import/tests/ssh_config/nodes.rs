//! The folder, its servers and what is told about them.

use std::rc::Rc;

use mrx_core::{
    AuthKind, Command, Document, Expect, ExpectedPassword, ImportOptions, LoginChange, NodeKind,
};
use mrx_import::{Contents, NoteKind};

use crate::sample::{Home, names, read, server};

const PLAIN: ImportOptions = ImportOptions {
    commands: false,
    fill_passwords: false,
};

/// How many folders and servers are new.
fn import(document: &mut Document, contents: Contents) -> (usize, usize) {
    let import = Rc::new(contents.import);
    let plan = document.plan_import(&import, PLAIN).ok().unwrap();
    let options = PLAIN;
    let command = Command::Import { import, options };
    document.apply(command, LoginChange::Refuse).unwrap();
    (plan.folders, plan.servers)
}

#[test]
fn tunnel_is_told_in_the_description() {
    let jump = "Needs ProxyJump: a direct connection may not work";
    let command = "Needs ProxyCommand: a direct connection may not work";
    for (lines, expected) in [
        ("ProxyJump gate", jump),
        ("ProxyCommand nc %h %p", command),
        ("ProxyJump gate\n ProxyCommand x", jump),
        ("ProxyJump none\n ProxyCommand x", command),
        ("ProxyCommand none", ""),
        ("ProxyCommand none %h %p", command),
        ("User x", ""),
    ] {
        let contents = read(&format!("Host web\n {lines}"));
        assert_eq!(server(&contents, "web").description, expected, "{lines}");
        let noted = names(&contents, &NoteKind::Tunnel);
        assert_eq!(!noted.is_empty(), !expected.is_empty(), "{lines}");
    }
}

#[test]
fn folder_has_the_user_and_the_keys_that_are_there() {
    let home = Home::new();
    let folder = |home: &Home| home.read("Host web").import.nodes.swap_remove(0);
    let bare = folder(&home);
    assert!(bare.name == "SSH config" && bare.origin.key.is_empty());
    assert_eq!(bare.own.user.as_deref(), Some("tester"));
    assert_eq!(bare.own.auth, Some(AuthKind::Password));
    assert_eq!(bare.own.key_files, None);

    for name in ["id_ed25519", "id_rsa", "id_rsa.pub", "id_dsa", "id_ecdsa/x"] {
        home.write(name, "");
    }
    let own = folder(&home).own;
    assert_eq!(own.auth, Some(AuthKind::KeyFile));
    let expected = [home.ssh("id_rsa"), home.ssh("id_ed25519")];
    assert_eq!(own.key_files, Some(expected.into()));
}

#[test]
fn server_expects_what_the_file_says() {
    let contents = read("Host web\nHost db\n User x\n Port 7");
    let expects = |name| server(&contents, name).expects.as_ref().unwrap();
    let (web, db) = (expects("web"), expects("db"));
    assert!(web.port == Expect::Exactly(22) && web.user == Expect::FromFolder);
    assert!(db.port == Expect::Exactly(7) && db.user == Expect::Exactly(Some("x".to_owned())));
    assert!(web.password == ExpectedPassword::Ask && web.command.is_none());
}

#[test]
fn other_settings_are_counted() {
    let text = "Host web\n ForwardAgent yes\n LocalCommand rm x\nHost *\n forwardagent no";
    let contents = read(text);
    let notes: Vec<_> = contents
        .notes
        .into_iter()
        .map(|note| match note.kind {
            NoteKind::Unsupported(name) => (name, note.times),
            _ => panic!("{note:?}"),
        })
        .collect();
    let expected = [("ForwardAgent", 2), ("LocalCommand", 1)];
    assert_eq!(
        notes,
        expected.map(|(name, times)| (name.to_owned(), times))
    );
}

#[test]
fn second_import_adds_only_the_new_server() {
    let home = Home::new();
    let mut document = Document::default();
    let text = "Host web\n HostName 192.0.2.1\n IdentityFile /a\nHost bad\n User ${NO}";
    assert_eq!(import(&mut document, home.read(text)), (1, 2));
    assert_eq!(import(&mut document, home.read(text)), (0, 0));
    let more = format!("Host db\n Port 7\n{text}\n Port 9");
    assert_eq!(import(&mut document, home.read(more)), (0, 1));

    let folder = document.tree.children(None)[0];
    let children = document.tree.children(Some(folder));
    let (web, bad, db) = (children[0], children[1], children[2]);
    let settings = |id| document.tree.resolve(id).unwrap();
    assert_eq!(settings(web).user.value.as_deref(), Some("tester"));
    assert_eq!(settings(bad).user.value, None);
    assert_eq!((settings(web).port.value, settings(db).port.value), (22, 7));
    let node = document.tree.get(web).unwrap();
    assert!(matches!(&node.kind, NodeKind::Server { host, .. } if host == "192.0.2.1"));
}
