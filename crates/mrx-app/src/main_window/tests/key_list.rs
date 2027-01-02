//! Several key files of one server.

mod shown;

use std::path::PathBuf;

use gpui_kit::Role;
use gpui_kit::test::TestQueryExt as _;
use mrx_core::{AuthKind, Command, NodeId, SecretKind};

use super::*;

const LIST: &str = "Also tried, in this order";

fn keys(names: &[&str]) -> Option<Vec<PathBuf>> {
    Some(names.iter().map(PathBuf::from).collect())
}

impl Fixture {
    /// A selected folder with these keys. Without a server in it a change of them is no other
    /// login.
    async fn with_keys(names: &[&str], cx: &mut TestAppContext) -> (Self, NodeId) {
        let fixture = Self::new(cx).await;
        fixture.make_tall(cx);
        let id = fixture.folder(None, "EU", cx);
        fixture.set(id, cx, |own| own.key_files = keys(names));
        fixture.select("EU", cx);
        (fixture, id)
    }

    fn save_passphrase(&self, id: NodeId, cx: &mut TestAppContext) {
        let command = Command::SetSecret {
            id,
            kind: SecretKind::Passphrase,
            value: Some("s3cret".into()),
        };
        self.run(command, cx);
    }

    /// The buttons of the list, as a screen reader names them.
    fn removes(&self, cx: &mut TestAppContext) -> Vec<String> {
        self.frame(cx);
        self.window(cx, |window, _| {
            let buttons = window.find_all_by_role(Role::Button);
            let labels = buttons.iter().filter_map(|button| button.label());
            let labels = labels.filter(|label| label.starts_with("Remove key "));
            labels.map(str::to_owned).collect()
        })
    }

    fn remove(&self, index: usize, cx: &mut TestAppContext) {
        self.frame(cx);
        self.window(cx, |window, cx| window.click(("key-remove", index), cx));
        self.frame(cx);
    }
}

#[gpui_kit::test]
async fn other_keys_stay_when_the_first_changes(cx: &mut TestAppContext) {
    let (fixture, id) = Fixture::with_keys(&["a", "b", "c"], cx).await;
    let own = |cx: &mut TestAppContext| fixture.own(id, cx).key_files;
    let texts = fixture.texts(cx);
    assert!(texts.contains(LIST), "{texts}");
    assert_eq!(fixture.removes(cx), ["Remove key 2: b", "Remove key 3: c"]);
    fixture.type_and_leave("prop-key", "x", cx);
    assert_eq!(own(cx), keys(&["x", "b", "c"]));
    assert_eq!(fixture.value_of("prop-key", cx), "x");

    fixture.remove(0, cx);
    assert_eq!(own(cx), keys(&["x", "c"]));
    assert_eq!(fixture.removes(cx), ["Remove key 2: c"]);
    // An empty field gives up only the first one.
    fixture.type_and_leave("prop-key", "", cx);
    assert_eq!(own(cx), keys(&["c"]));
    assert_eq!(fixture.value_of("prop-key", cx), "c");
    assert!(!fixture.texts(cx).contains(LIST));
    fixture.type_and_leave("prop-key", "", cx);
    assert_eq!(own(cx), None);
    assert!(!fixture.has("prop-key", cx), "it is inherited again");
}

#[gpui_kit::test]
async fn inherit_gives_up_all_keys(cx: &mut TestAppContext) {
    let (fixture, id) = Fixture::with_keys(&["a", "b"], cx).await;
    fixture.click("prop-key-inherit", cx);
    assert_eq!(fixture.own(id, cx).key_files, None);
    // Of an import: no key, whatever the folder says.
    fixture.set(id, cx, |own| own.key_files = keys(&[]));
    assert_eq!(fixture.value_of("prop-key", cx), "");
    fixture.type_and_leave("prop-key", "a", cx);
    assert_eq!(fixture.own(id, cx).key_files, keys(&["a"]));
    fixture.set(id, cx, |own| own.key_files = keys(&[]));
    fixture.click("prop-key-inherit", cx);
    assert_eq!(fixture.own(id, cx).key_files, None);
}

/// It would be tried twice, and nobody could tell the two buttons apart.
#[gpui_kit::test]
async fn a_key_is_in_the_list_once(cx: &mut TestAppContext) {
    let (fixture, id) = Fixture::with_keys(&["a", "b", "c"], cx).await;
    fixture.type_and_leave("prop-key", "c", cx);
    assert_eq!(fixture.own(id, cx).key_files, keys(&["c", "b"]));
    fixture.set(id, cx, |own| own.key_files = keys(&["a", "a", "b", "b"]));
    assert_eq!(fixture.removes(cx), ["Remove key 2: b"]);
    fixture.remove(0, cx);
    assert_eq!(fixture.own(id, cx).key_files, keys(&["a", "a"]));
}

/// The passphrase was saved for the first key.
#[gpui_kit::test]
async fn only_another_first_key_drops_the_passphrase(cx: &mut TestAppContext) {
    let (fixture, id) = Fixture::with_keys(&["a", "b", "c"], cx).await;
    fixture.save_passphrase(id, cx);
    let has_passphrase = |cx: &mut TestAppContext| fixture.own(id, cx).passphrase.is_some();
    fixture.remove(1, cx);
    assert!(!fixture.has_dialog(cx) && has_passphrase(cx));
    assert_eq!(fixture.own(id, cx).key_files, keys(&["a", "b"]));

    for (text, expected) in [("x", keys(&["x", "b"])), ("", keys(&["b"]))] {
        fixture.set(id, cx, |own| own.key_files = keys(&["a", "b"]));
        fixture.save_passphrase(id, cx);
        fixture.type_and_leave("prop-key", text, cx);
        assert!(fixture.has("remove-agree", cx), "{text:?}");
        fixture.press("enter", cx);
        assert!(has_passphrase(cx), "{text:?}");
        assert_eq!(fixture.value_of("prop-key", cx), "a", "{text:?}");
        fixture.type_and_leave("prop-key", text, cx);
        fixture.choose("remove-agree", cx);
        assert!(!has_passphrase(cx), "{text:?}");
        assert_eq!(fixture.own(id, cx).key_files, expected, "{text:?}");
    }

    fixture.set(id, cx, |own| own.key_files = keys(&["a", "b"]));
    fixture.save_passphrase(id, cx);
    fixture.click("prop-key-inherit", cx);
    fixture.press("enter", cx);
    assert!(has_passphrase(cx), "nobody has agreed");
    assert_eq!(fixture.own(id, cx).key_files, keys(&["a", "b"]));
    assert_eq!(fixture.value_of("prop-key", cx), "a");
    assert_eq!(fixture.removes(cx), ["Remove key 2: b"]);
    fixture.click("prop-key-inherit", cx);
    fixture.choose("remove-agree", cx);
    let own = fixture.own(id, cx);
    assert!(own.key_files.is_none() && own.passphrase.is_none());
}

#[gpui_kit::test]
async fn a_key_can_come_from_the_window_of_the_system(cx: &mut TestAppContext) {
    let (fixture, id) = Fixture::with_keys(&["a", "b"], cx).await;
    for (chosen, expected) in [(None, ["a", "b"]), (Some("x"), ["x", "b"])] {
        fixture.click("prop-key-browse", cx);
        cx.simulate_path_prompt_response(|_| chosen.map(|path| vec![path.into()]));
        cx.run_until_parked();
        assert_eq!(fixture.own(id, cx).key_files, keys(&expected));
    }
}

/// A key can log in without a question, so another list of them is another login.
#[gpui_kit::test]
async fn removing_a_key_that_is_in_use_asks(cx: &mut TestAppContext) {
    let (fixture, folder) = Fixture::with_keys(&["a", "b"], cx).await;
    let id = fixture.server(Some(folder), "web-01", cx);
    fixture.set(id, cx, |own| {
        (own.auth, own.key_files) = (Some(AuthKind::KeyFile), keys(&["a", "b"]));
    });
    fixture.double_click_row("EU", cx);
    fixture.select("web-01", cx);
    fixture.remove(0, cx);
    assert!(fixture.has("login-agree", cx));
    fixture.press("enter", cx);
    assert_eq!(fixture.own(id, cx).key_files, keys(&["a", "b"]));
    fixture.remove(0, cx);
    fixture.choose("login-agree", cx);
    assert_eq!(fixture.own(id, cx).key_files, keys(&["a"]));
}
