//! How the settings of mRemoteNG become the ones of the tree.

use mrx_core::{Expect, ExpectedPassword, Props, SecretSource};

use crate::check::{contents, login, node};
use crate::sample::{folder, prod, ssh};

const PASSWORD: &str = "QUFB";

pub fn text(value: &str) -> Option<String> {
    Some(value.to_owned())
}

fn found(port: u16, user: &str, command: &str, password: Option<&str>) -> Login {
    let password = password.map(str::to_owned);
    (port, user.to_owned(), command.to_owned(), password)
}

type Login = (u16, String, String, Option<String>);

#[test]
fn example_of_the_plan() {
    let eu = folder("EU", vec![ssh("web-02").heir()]).heir();
    let web = ssh("web-01").with("Username", "root");
    let items = [prod(vec![eu, web])];
    let expected = found(2222, "admin", "", Some("Prod"));
    assert_eq!(login(&items, "web-02"), expected);
    assert_eq!(login(&items, "web-01"), found(22, "root", "", None));

    let list = contents(&items);
    assert!(node(&list, "web-02").own == Props::default());
    assert!(node(&list, "EU").own == Props::default());
}

#[test]
fn user_of_a_server() {
    let own = ssh("own").with("Username", "root");
    let list = contents(&[
        prod(vec![own, ssh("heir").heir(), ssh("nobody")]),
        ssh("top"),
    ]);
    for (name, user) in [
        ("own", text("root")),
        ("heir", None),
        ("nobody", text("")),
        ("top", None),
    ] {
        assert!(node(&list, name).own.user == user, "{name}");
    }
    // Without a password it takes the user that its folder gets some day.
    let user = |name| &node(&list, name).expects.as_ref().unwrap().user;
    assert!(*user("top") == Expect::FromFolder);
    assert!(*user("nobody") == Expect::Exactly(None));
}

#[test]
fn password_never_goes_to_a_user_of_the_folder() {
    let own = ssh("own").with("Password", PASSWORD);
    let nobody = folder("a", vec![ssh("heir").heir()]).with("Password", PASSWORD);
    let list = contents(&[own, nobody]);
    for name in ["own", "heir"] {
        let user = &node(&list, name).expects.as_ref().unwrap().user;
        assert!(*user == Expect::Exactly(None), "{name}");
    }
}

#[test]
fn user_of_a_folder() {
    let empty = |name: &str, children| folder(name, children);
    let list = contents(&[prod(vec![
        empty("unused", vec![ssh("a")]),
        empty("used", vec![ssh("b").heir()]),
        empty("password", vec![]).with("Password", PASSWORD),
        empty(
            "above",
            vec![
                empty("inner", vec![])
                    .with("Password", PASSWORD)
                    .with("InheritUsername", "true"),
            ],
        ),
    ])]);
    for (name, user) in [
        ("Prod", text("admin")),
        ("unused", None),
        ("used", text("")),
        ("password", text("")),
        ("above", text("")),
        ("inner", None),
    ] {
        assert!(node(&list, name).own.user == user, "{name}");
    }
}

#[test]
fn password_of_a_server() {
    let own = ssh("own").with("Password", PASSWORD);
    let list = contents(&[prod(vec![own, ssh("heir").heir(), ssh("without")])]);
    let folder = node(&list, "Prod").origin.clone();
    for (name, password, expected) in [
        ("own", Some(SecretSource::Ask), ExpectedPassword::Own),
        ("heir", None, ExpectedPassword::Folder(folder)),
        ("without", Some(SecretSource::Ask), ExpectedPassword::Ask),
    ] {
        let node = node(&list, name);
        assert_eq!(node.own.password, password);
        assert!(node.expects.as_ref().unwrap().password == expected);
        assert_eq!(node.own.auth, None);
    }
    let encrypted: Vec<_> = list.passwords.iter().map(|(_, text)| text).collect();
    assert_eq!(encrypted, ["UHJvZA==", PASSWORD]);
}

#[test]
fn server_without_password_asks() {
    let items = [prod(vec![ssh("web").with("Username", "root")])];
    assert_eq!(login(&items, "web"), found(22, "root", "", None));
}

#[test]
fn empty_folder_password_stops_inheritance() {
    let b = folder("B", vec![ssh("c").heir()]);
    let items = [prod(vec![b])];
    assert_eq!(login(&items, "c"), found(3389, "", "", None));
    let list = contents(&items);
    assert_eq!(node(&list, "B").own.password, Some(SecretSource::Ask));
    let list = contents(&[prod(vec![folder("B", vec![ssh("c")])])]);
    assert_eq!(node(&list, "B").own.password, None);
}

#[test]
fn top_node_ignores_inherit() {
    let web = ssh("web").heir().with("Username", "root");
    let items = [web.with("Port", "2200").with("Password", PASSWORD)];
    assert_eq!(login(&items, "web"), found(2200, "root", "", Some("web")));
}

#[test]
fn inherit_missing_means_false() {
    let web = ssh("web").with("Username", "root");
    let explicit = web
        .clone()
        .with("InheritUsername", "False")
        .with("InheritPort", "");
    for web in [web, explicit] {
        let expected = found(22, "root", "", None);
        assert_eq!(login(&[prod(vec![web])], "web"), expected);
    }
}

/// The file repeats the inherited value. The folder is the one that counts.
#[test]
fn inherited_value_comes_from_the_folder() {
    let web = ssh("web")
        .heir()
        .with("Port", "abc")
        .with("Username", "x\ny")
        .with("Password", PASSWORD);
    let items = [prod(vec![web])];
    let expected = found(2222, "admin", "", Some("Prod"));
    assert_eq!(login(&items, "web"), expected);
    let list = contents(&items);
    assert!(list.notes.is_empty());
    // A second one would make the whole list a contradiction.
    let encrypted: Vec<_> = list.passwords.iter().map(|(_, text)| text).collect();
    assert_eq!(encrypted, ["UHJvZA=="]);
}
