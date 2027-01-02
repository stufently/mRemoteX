//! After an import from mRemoteNG: a key for the folders whose servers came without a password.

mod kept;

use mrx_core::{AuthKind, Command, NodeId, Resolved, SecretKind, Source};

use super::*;
use crate::main_window::tests::leaks;

const PUTTY: &str = "mRemoteNG keeps PuTTY keys outside of this file.";
const GONE: &str = "This folder is not there any more.";

/// `STANDARD` with one more server in its folder, which has no password.
fn with_keyless() -> String {
    let asks = node("asks", "SSH2", "192.0.2.12", "");
    let first = STANDARD.find("<Node Name=\"web-01\"").unwrap();
    format!("{}{asks}{}", &STANDARD[..first], &STANDARD[first..])
}

impl Fixture {
    fn import_all(&self, cx: &mut TestAppContext) {
        self.choose("import-submit", cx);
        self.wait_for_import(cx);
    }

    fn has_key_button(&self, index: usize, cx: &mut TestAppContext) -> bool {
        self.frame(cx);
        self.window(cx, |window, _| {
            window.try_find(("import-key", index)).is_some()
        })
    }

    /// The button opens the window of the system. Nobody has chosen a file yet.
    fn ask_for_key(&self, index: usize, cx: &mut TestAppContext) {
        self.frame(cx);
        self.window(cx, |window, cx| window.click(("import-key", index), cx));
        assert!(cx.did_prompt_for_paths());
    }

    fn give_key(&self, path: &str, cx: &mut TestAppContext) {
        cx.simulate_path_prompt_response(|_| Some(vec![path.into()]));
        cx.run_until_parked();
        self.frame(cx);
    }

    fn choose_key(&self, index: usize, path: &str, cx: &mut TestAppContext) {
        self.ask_for_key(index, cx);
        self.give_key(path, cx);
    }

    fn named(&self, name: &str, cx: &mut TestAppContext) -> NodeId {
        self.tree(cx).find(name)[0]
    }

    fn login(&self, name: &str, cx: &mut TestAppContext) -> Resolved {
        let id = self.named(name, cx);
        self.tree(cx).resolve(id).unwrap()
    }
}

#[gpui_kit::test]
async fn a_key_is_only_for_servers_without_a_password(cx: &mut TestAppContext) {
    // Here passwords can be saved on every system.
    let fixture = leaks::open_folder(tempfile::tempdir().unwrap(), cx).await;
    fixture.import(&with_keyless(), cx);
    fixture.does_not_show(&[PUTTY], cx);
    fixture.click("import-passwords", cx);
    fixture.wait_for_import(cx);
    fixture.import_all(cx);
    fixture.shows(&[PUTTY, "Prod: 1 server"], cx);
    assert!(!fixture.has_key_button(1, cx));
    let prod = fixture.named("Prod", cx);
    let before = fixture.own(prod, cx);

    // No file was chosen, or the question about the servers was refused.
    fixture.ask_for_key(0, cx);
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    fixture.choose_key(0, "new-key", cx);
    assert!(fixture.has("login-agree", cx));
    // The others go on with their passwords.
    fixture.shows(&["asks (192.0.2.12)"], cx);
    fixture.does_not_show(&["web-01 (", "web-02 ("], cx);
    fixture.press("escape", cx);
    assert!(fixture.own(prod, cx) == before);

    fixture.choose_key(0, "new-key", cx);
    fixture.choose("login-agree", cx);
    let mut expected = before.clone();
    expected.auth = Some(AuthKind::KeyFile);
    expected.key_files = Some(vec!["new-key".into()]);
    assert!(fixture.own(prod, cx) == expected, "other settings are lost");
    fixture.shows(&["Key now: new-key"], cx);
    let asks = fixture.login("asks", cx);
    assert!(asks.auth.value == AuthKind::KeyFile && asks.auth.from == Source::Folder(prod));
    assert_eq!(asks.key_files.value, [PathBuf::from("new-key")]);
    for name in ["web-01", "web-02"] {
        assert!(
            fixture.login(name, cx).auth.value == AuthKind::Password,
            "{name}"
        );
    }
    let saved = fixture.saved_secret(prod, SecretKind::Password, cx);
    assert_eq!(saved.as_deref(), Some("Test-Pass-1"));
    fixture.wait_until_saved(cx);
}

#[gpui_kit::test]
async fn a_folder_gets_the_private_key_next_to_a_public_one(cx: &mut TestAppContext) {
    let fixture = Fixture::importing(STANDARD, cx).await;
    fixture.import_all(cx);
    let dir = tempfile::tempdir().unwrap();
    let [private, public] = ["id", "id.pub"].map(|name| dir.path().join(name));
    for file in [&private, &public] {
        std::fs::write(file, "").unwrap();
    }
    fixture.choose_key(0, public.to_str().unwrap(), cx);
    fixture.choose("login-agree", cx);
    let prod = fixture.named("Prod", cx);
    assert_eq!(fixture.own(prod, cx).key_files, Some(vec![private]));
}

#[gpui_kit::test]
async fn a_folder_that_has_gone_gets_no_key(cx: &mut TestAppContext) {
    let fixture = Fixture::importing(STANDARD, cx).await;
    fixture.import_all(cx);
    fixture.shows(&["Prod: 2 servers"], cx);
    let id = fixture.named("Prod", cx);
    fixture.ask_for_key(0, cx);
    fixture.run(Command::Remove { id }, cx);
    let tree = fixture.tree(cx);
    fixture.give_key("new-key", cx);
    assert!(fixture.tree(cx) == tree && !fixture.has("login-agree", cx));
    fixture.shows(&["Prod", GONE], cx);
    assert!(!fixture.has_key_button(0, cx));
}

/// The window of the system can stay open longer.
#[gpui_kit::test]
async fn a_key_for_a_closed_window_changes_nothing(cx: &mut TestAppContext) {
    let fixture = Fixture::importing(STANDARD, cx).await;
    fixture.import_all(cx);
    let tree = fixture.tree(cx);
    fixture.ask_for_key(0, cx);
    fixture.press("escape", cx);
    fixture.give_key("new-key", cx);
    assert!(!fixture.has_dialog(cx) && fixture.tree(cx) == tree);
}

/// Without a folder there is nothing to set the key for all of them.
#[gpui_kit::test]
async fn servers_without_a_folder_are_told_about(cx: &mut TestAppContext) {
    let start = STANDARD.find("<Node").unwrap();
    let alone = [
        node("one", "SSH2", "192.0.2.12", ""),
        node("two", "SSH2", "192.0.2.13", ""),
        node("win", "RDP", "192.0.2.14", ""),
    ];
    let xml = format!("{}{}{END}", &STANDARD[..start], alone.concat());
    let fixture = Fixture::importing(&xml, cx).await;
    fixture.import_all(cx);
    let hint = "2 servers without a password are in no imported folder. Set their key in the \
                properties of each.";
    fixture.shows(&[PUTTY, hint], cx);
    assert!(!fixture.has_key_button(0, cx));
}
