//! A folder that has keys already, and very many folders.

use super::*;

const REPLACE: &str = "import-key-agree";

/// Moved by the user, with two keys and a saved passphrase. A second import brings a server.
#[gpui_kit::test]
async fn a_key_that_is_there_goes_only_after_a_question(cx: &mut TestAppContext) {
    let fixture = leaks::open_folder(tempfile::tempdir().unwrap(), cx).await;
    fixture.import(STANDARD, cx);
    fixture.import_all(cx);
    fixture.choose("import-close", cx);
    let prod = fixture.named("Prod", cx);
    let parent = Some(fixture.folder(None, "Mine", cx));
    let (id, index) = (prod, 0);
    fixture.run(Command::Move { id, parent, index }, cx);
    fixture.set(prod, cx, |own| {
        own.auth = Some(AuthKind::KeyFile);
        own.key_files = Some(vec!["old-key".into(), "other-key".into()]);
    });
    let command = Command::SetSecret {
        id,
        kind: SecretKind::Passphrase,
        value: Some("s3cret".into()),
    };
    fixture.run(command, cx);

    fixture.import(&with_keyless(), cx);
    fixture.import_all(cx);
    fixture.shows(&["Prod: 1 server", "Key now: old-key and 1 more"], cx);
    fixture.does_not_show(&["Mine: "], cx);
    let before = fixture.own(prod, cx);
    fixture.choose_key(0, "new-key", cx);
    fixture.shows(&["Replace the key of \"Prod\"?", "old-key"], cx);
    fixture.press("enter", cx);
    assert!(!fixture.has(REPLACE, cx) && fixture.own(prod, cx) == before);
    // The same key is no other one.
    fixture.choose_key(0, "old-key", cx);
    assert!(!fixture.has(REPLACE, cx) && fixture.own(prod, cx) == before);

    // Another one takes its place while the question is open: that one was not in it.
    fixture.choose_key(0, "new-key", cx);
    fixture.set(prod, cx, |own| {
        own.key_files = Some(vec!["third-key".into(), "other-key".into()]);
    });
    let before = fixture.own(prod, cx);
    fixture.choose(REPLACE, cx);
    fixture.shows(&["Replace the key of \"Prod\"?", "third-key"], cx);
    assert!(fixture.has(REPLACE, cx) && fixture.own(prod, cx) == before);
    fixture.choose(REPLACE, cx);
    fixture.choose("login-agree", cx);
    let own = fixture.own(prod, cx);
    let expected = ["new-key", "other-key"].map(PathBuf::from);
    assert_eq!(own.key_files.as_deref(), Some(&expected[..]));
    assert!(own.passphrase.is_none() && own.auth == Some(AuthKind::KeyFile));
    fixture.shows(&["Key now: new-key and 1 more"], cx);
}

/// The key of a folder above, and one that nobody uses.
#[gpui_kit::test]
async fn the_key_of_now_says_whether_it_is_used(cx: &mut TestAppContext) {
    let fixture = Fixture::importing(STANDARD, cx).await;
    fixture.import_all(cx);
    let mine = fixture.folder(None, "Mine", cx);
    let (id, parent, index) = (fixture.named("Prod", cx), Some(mine), 0);
    fixture.run(Command::Move { id, parent, index }, cx);
    fixture.does_not_show(&["Key now"], cx);
    fixture.set(mine, cx, |own| {
        own.key_files = Some(vec!["a\u{202e}b".into()]);
    });
    let key = "Key now: a\u{fffd}b — from \"Mine\"";
    let unused = "Not used: the login is with a password.";
    fixture.shows(&[key, unused], cx);
    fixture.set(mine, cx, |own| own.auth = Some(AuthKind::KeyFile));
    fixture.shows(&[key], cx);
    fixture.does_not_show(&[unused], cx);
}

#[gpui_kit::test]
async fn very_many_folders_stay_in_their_place(cx: &mut TestAppContext) {
    let folders: String = (0..60)
        .map(|number| {
            let server = node(&format!("web-{number}x"), "SSH2", "192.0.2.12", "");
            format!("<Node Name=\"dir-{number}x\" Type=\"Container\">{server}</Node>")
        })
        .collect();
    let fixture = Fixture::importing(&with_nodes(&folders), cx).await;
    fixture.import_all(cx);
    // The one of the file comes first.
    fixture.shows(&["Prod: 2 servers", "dir-48x: 1 server", "and 11 more"], cx);
    fixture.does_not_show(&["dir-49x"], cx);
    let height = fixture.window(cx, |window, _| {
        window.find("import-key-folders").bounds().size.height
    });
    assert!(height > px(100.) && height < px(300.), "{height}");
    let rows = fixture.window(cx, |window, _| {
        [0_usize, 1].map(|index| window.find(("import-key", index)).bounds())
    });
    assert!(rows[1].top() >= rows[0].bottom(), "the rows are squeezed");
    // The keyboard gets to every button, and the list goes with it.
    let last = fixture.window(cx, |window, _| {
        window
            .find(("import-key", 49_usize))
            .label()
            .unwrap()
            .to_owned()
    });
    assert_eq!(last, "Choose key for dir-48x…");
    fixture.click("import-report", cx);
    for _ in 0..50 {
        fixture.press("tab", cx);
    }
    fixture.frame(cx);
    let (list, button) = fixture.window(cx, |window, _| {
        let button = window.find(("import-key", 49_usize));
        assert_eq!(button.focused(), Some(true));
        (window.find("import-key-folders").bounds(), button.bounds())
    });
    assert!(button.bottom() <= list.bottom() && button.top() >= list.top());
}
