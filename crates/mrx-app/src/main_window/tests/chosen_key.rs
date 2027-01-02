//! A key file that is chosen for a node in the properties.

use std::fs;
use std::path::{Path, PathBuf};

use gpui_kit::test::TestEventExt as _;
use mrx_core::{AuthKind, Props, SecretKind};

use super::*;

const PASSWORD: &str = "correct horse";

impl Fixture {
    /// The window of the system gives this file.
    fn browse(&self, path: &Path, cx: &mut TestAppContext) {
        self.click("prop-key-browse", cx);
        cx.simulate_path_prompt_response(|_| Some(vec![path.to_owned()]));
        cx.run_until_parked();
        self.frame(cx);
    }

    fn type_key(&self, path: &Path, cx: &mut TestAppContext) {
        self.click("prop-key-own", cx);
        self.type_and_leave("prop-key", path.to_str().unwrap(), cx);
    }
}

#[gpui_kit::test]
async fn the_private_key_next_to_a_public_one_is_taken(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    let dir = tempfile::tempdir().unwrap();
    for name in ["id", "id.pub", "a.b", "a.b.PUB", "alone.pub", "folder.pub"] {
        fs::write(dir.path().join(name), "").unwrap();
    }
    fs::create_dir(dir.path().join("folder")).unwrap();
    // Without a server in it nothing logs in, so nobody is asked.
    let id = fixture.folder(None, "EU", cx);
    fixture.select("EU", cx);
    for (chosen, expected) in [
        ("id.pub", "id"),
        ("id", "id"),
        ("a.b.PUB", "a.b"),
        ("alone.pub", "alone.pub"),
        ("folder.pub", "folder.pub"),
    ] {
        fixture.set(id, cx, |own| own.key_files = None);
        fixture.browse(&dir.path().join(chosen), cx);
        let keys = fixture.own(id, cx).key_files;
        assert_eq!(keys, Some(vec![dir.path().join(expected)]), "{chosen}");
    }
}

/// Otherwise the server goes on asking for a password, and nobody knows why.
#[gpui_kit::test]
async fn a_chosen_key_is_the_way_to_log_in(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    let ways: [fn(&Fixture, &Path, &mut TestAppContext); 2] = [Fixture::browse, Fixture::type_key];
    for (name, choose) in ["web-01", "web-02"].into_iter().zip(ways) {
        let id = fixture.server(None, name, cx);
        fixture.save_password(id, PASSWORD, cx);
        fixture.select(name, cx);
        let before = fixture.own(id, cx);
        let path = PathBuf::from("keys/new");
        choose(&fixture, &path, cx);
        // One question about both changes.
        assert!(fixture.has("login-agree", cx), "{name}");
        fixture.press("escape", cx);
        assert!(!fixture.has_dialog(cx));
        assert!(fixture.own(id, cx) == before, "{name}: nobody has agreed");

        choose(&fixture, &path, cx);
        fixture.choose("login-agree", cx);
        assert!(!fixture.has_dialog(cx));
        let expected = Props {
            auth: Some(AuthKind::KeyFile),
            key_files: Some(vec![path]),
            ..before
        };
        assert!(fixture.own(id, cx) == expected, "{name}");
        let saved = fixture.saved_secret(id, SecretKind::Password, cx);
        assert_eq!(saved.as_deref(), Some(PASSWORD), "{name}");
    }
}

#[gpui_kit::test]
async fn a_login_with_a_key_stays_inherited(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    let folder = fixture.folder(None, "EU", cx);
    fixture.set(folder, cx, |own| own.auth = Some(AuthKind::KeyFile));
    let id = fixture.server(Some(folder), "web-01", cx);
    fixture.double_click_row("EU", cx);
    fixture.select("web-01", cx);
    fixture.type_key(Path::new("keys/new"), cx);
    fixture.choose("login-agree", cx);
    let own = fixture.own(id, cx);
    assert_eq!(own.key_files, Some(vec!["keys/new".into()]));
    assert_eq!(own.auth, None);
}

/// Its end names the file.
#[gpui_kit::test]
async fn the_end_of_a_long_path_is_in_view(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    let id = fixture.server(None, "web-01", cx);
    let path = format!("/home/somebody/{}id_ed25519", "a-long-folder/".repeat(6));
    fixture.set(id, cx, |own| {
        own.key_files = Some(vec![path.clone().into()])
    });
    fixture.select("web-01", cx);
    fixture.frame(cx);
    let hidden = |cx: &mut TestAppContext| {
        fixture.main.read_with(cx, |main, cx| {
            main.stage.properties().unwrap().read(cx).hidden_of_key(cx)
        })
    };
    let [left, right] = hidden(cx);
    assert!(left > px(50.) && right < px(1.), "{left:?}, {right:?}");

    let at = fixture.window(cx, |window, _| window.find("prop-key").bounds().center());
    fixture.window(cx, |window, cx| window.pointer_move(at, None, cx));
    fixture.wait(Duration::from_secs(2), cx);
    assert_eq!(fixture.value_of("whole-text", cx), path);
}

#[gpui_kit::test]
async fn an_inherited_path_is_under_the_pointer(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    let folder = fixture.folder(None, "EU", cx);
    let path = format!("/home/somebody/{}id_ed25519", "a-long-folder/".repeat(6));
    fixture.set(folder, cx, |own| {
        own.key_files = Some(vec![path.clone().into()])
    });
    fixture.server(Some(folder), "web-01", cx);
    fixture.double_click_row("EU", cx);
    fixture.select("web-01", cx);
    fixture.window(cx, |window, cx| {
        let at = window.find(("prop-key", 1_usize)).bounds().center();
        window.pointer_move(at, None, cx);
    });
    fixture.wait(Duration::from_secs(2), cx);
    assert!(fixture.has("whole-text", cx));
    assert_eq!(fixture.value_of("whole-text", cx), path);
}

/// The disk is slow, and the user goes on.
#[gpui_kit::test]
async fn a_late_answer_changes_nothing(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    let id = fixture.folder(None, "EU", cx);
    fixture.set(id, cx, |own| own.key_files = Some(vec!["old".into()]));
    fixture.select("EU", cx);
    let properties = |main: &MainWindow, _: &App| main.stage.properties().unwrap().clone();
    let properties = fixture.main.read_with(cx, properties);
    let workspace = fixture.workspace(cx).unwrap();
    for by_typing in [true, false] {
        fixture.click("prop-key", cx);
        fixture.press("end", cx);
        // Nothing else runs until the end of this.
        fixture.window(cx, |window, cx| {
            properties.update(cx, |properties, cx| {
                properties.take_key(id, "chosen".into(), window, cx);
            });
            if by_typing {
                return window.input("er", cx);
            }
            workspace.update(cx, |workspace, cx| {
                let props = Props {
                    key_files: Some(vec!["other".into()]),
                    ..Props::default()
                };
                let set = mrx_core::Command::SetProps { id, props };
                workspace
                    .run(set, mrx_core::LoginChange::Allow, cx)
                    .unwrap();
            });
        });
        let (key, text) = match by_typing {
            true => ("old", "older"),
            false => ("other", "other"),
        };
        assert_eq!(fixture.own(id, cx).key_files, Some(vec![key.into()]));
        assert_eq!(fixture.value_of("prop-key", cx), text);
        fixture.press("escape", cx);
    }
}
