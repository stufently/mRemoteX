//! Which entry becomes a server, and what is told about it.

use mrx_core::{Document, Expect, ExpectedPassword, NodeKind, SecretSource};
use mrx_import::NoteKind;

use crate::check::{contents, give_passwords, import, node, noted};
use crate::sample::{folder, prod, ssh};

#[test]
fn other_protocols_are_kept_as_they_are_named() {
    for name in [
        "RDP",
        "VNC",
        "ARD",
        "Telnet",
        "Rlogin",
        "RAW",
        "HTTP",
        "HTTPS",
        "ICA",
        "PowerShell",
        "WSL",
        "Terminal",
        "AnyDesk",
        "IntApp",
        "Foo",
    ] {
        let item = ssh("win").with("Protocol", name);
        for (host, kept) in [
            ("192.0.2.30", "192.0.2.30"),
            ("", ""),
            ("a b/\nc", "a b/ c"),
        ] {
            let list = contents(&[item.clone().with("Hostname", host)]);
            let kind = NodeKind::Foreign {
                protocol: name.to_owned(),
                host: kept.to_owned(),
            };
            assert!(node(&list, "win").kind == kind, "{name}");
            assert!(list.notes.is_empty());
        }
    }
    let list = contents(&[ssh("win").without("Protocol")]);
    assert!(matches!(&node(&list, "win").kind,
        NodeKind::Foreign { protocol, .. } if protocol == "RDP"));
}

#[test]
fn both_versions_of_ssh_are_servers() {
    let list = contents(&[ssh("new"), ssh("old").with("Protocol", "SSH1")]);
    for name in ["new", "old"] {
        assert!(matches!(node(&list, name).kind, NodeKind::Server { .. }));
    }
    assert_eq!(noted(&list, NoteKind::Ssh1), Some(vec!["old"]));
}

#[test]
fn settings_of_a_foreign_node_follow_the_same_rules() {
    let rdp = |name| ssh(name).with("Protocol", "RDP").with("Port", "3390");
    let own = rdp("own")
        .with("Username", "root")
        .with("Password", "QUFB")
        .with("OpeningCommand", "sudo -i");
    let list = contents(&[prod(vec![own, rdp("heir").heir(), rdp("none")])]);
    let own = node(&list, "own");
    assert_eq!(own.own.port, Some(3390));
    assert!(own.own.user.as_deref() == Some("root"));
    assert!(own.expects.as_ref().unwrap().password == ExpectedPassword::Own);
    assert!(own.own.login_command.is_none());
    let heir = node(&list, "heir");
    assert!(heir.own.port.is_none() && heir.own.user.is_none() && heir.own.password.is_none());
    let expects = heir.expects.as_ref().unwrap();
    assert!(expects.port == Expect::Exactly(2222));
    assert!(expects.password == ExpectedPassword::Folder(node(&list, "Prod").origin.clone()));
    let none = node(&list, "none");
    assert!(none.own.user.as_deref() == Some(""));
    assert_eq!(none.own.password, Some(SecretSource::Ask));
}

/// It has none, and mRemoteNG writes 0.
#[test]
fn program_without_a_port_is_no_mistake() {
    let app = ssh("app").with("Protocol", "IntApp");
    for app in [
        app.clone().with("Port", "0"),
        app.clone().with("Port", ""),
        app.without("Port"),
    ] {
        let bad = ssh("bad").with("Protocol", "RDP").with("Port", "abc");
        let list = contents(&[app, bad]);
        assert_eq!(node(&list, "app").own.port, None);
        assert_eq!(node(&list, "bad").own.port, Some(22));
        assert_eq!(noted(&list, NoteKind::BadPort), Some(vec!["bad"]));
    }
}

/// Also where a folder in the tree has a port, which then stands for it.
#[test]
fn password_comes_later_without_a_port() {
    let app = |name| {
        let app = ssh(name).with("Protocol", "IntApp").with("Port", "0");
        app.with("Password", "QUFB")
    };
    let inner = folder("inner", vec![app("deep")]);
    let items = [prod(vec![ssh("heir").heir(), inner]), app("top")];
    let mut doc = Document::default();
    import(&mut doc, contents(&items).import, false);
    let mut list = contents(&items);
    give_passwords(&mut list);
    assert_eq!(import(&mut doc, list.import, false).filled, 2);
}

#[test]
fn password_manager_is_told() {
    let from = |name, value| ssh(name).with("ExternalCredentialProvider", value);
    let list = contents(&[
        from("no", "None"),
        from("empty", ""),
        from("yes", "DelineaSecretServer"),
        from("rdp", "Foo").with("Protocol", "RDP"),
    ]);
    let names = noted(&list, NoteKind::OutsideCredentials);
    assert_eq!(names, Some(vec!["yes", "rdp"]));
}

/// The password of a folder is missing for all who inherit it.
#[test]
fn password_manager_of_a_folder_is_told() {
    let inherits = "InheritExternalCredentialProvider";
    let provider = "ExternalCredentialProvider";
    let heir = |name| ssh(name).with(inherits, "true");
    let inner = folder("inner", vec![heir("deep")]).with(inherits, "true");
    let outer = folder("outer", vec![heir("heir"), ssh("own"), inner]);
    let plain = folder("plain", vec![heir("free").with(provider, "Foo")]);
    let list = contents(&[
        outer.with(provider, "Foo"),
        plain.with(provider, "None"),
        folder("alone", vec![]).with(provider, "Foo"),
        heir("top").with(provider, "None"),
    ]);
    let names = noted(&list, NoteKind::OutsideCredentials);
    let expected = vec!["outer", "heir", "inner", "deep", "alone"];
    assert_eq!(names, Some(expected));
}

#[test]
fn tunnel_is_told_and_stays_in_the_description() {
    let behind = |name| ssh(name).with("SSHTunnelConnectionName", "gate");
    let list = contents(&[
        behind("a"),
        behind("b").with("Descr", "Test"),
        behind("rdp").with("Protocol", "RDP").with("Descr", "Test"),
        behind("long").with("Descr", &"x".repeat(4096)),
    ]);
    assert_eq!(noted(&list, NoteKind::Tunnel), Some(vec!["a", "b", "long"]));
    let text = "Needs an SSH tunnel: a direct connection may not work";
    assert!(node(&list, "a").description == text);
    assert!(node(&list, "b").description == format!("{text}. Test"));
    assert!(node(&list, "rdp").description == "Test");
    assert!(node(&list, "long").description.starts_with(text));
}
