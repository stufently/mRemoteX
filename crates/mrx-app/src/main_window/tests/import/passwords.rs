//! The saved passwords of a file that has no password itself.

use mrx_core::SecretKind;

use super::*;
use crate::main_window::tests::leaks;

const SLOW: &str = include_str!("../../../../../mrx-import/tests/data/iterations.xml");

fn saved(fixture: &Fixture, name: &str, cx: &mut TestAppContext) -> Option<String> {
    let id = fixture.tree(cx).find(name)[0];
    fixture.saved_secret(id, SecretKind::Password, cx)
}

/// Here passwords can be saved on every system.
async fn importing(xml: &str, cx: &mut TestAppContext) -> Fixture {
    let fixture = leaks::open_folder(tempfile::tempdir().unwrap(), cx).await;
    fixture.import(xml, cx);
    fixture
}

#[gpui_kit::test]
async fn passwords_come_only_with_the_box(cx: &mut TestAppContext) {
    for clicks in [0, 1, 2] {
        let fixture = importing(STANDARD, cx).await;
        for _ in 0..clicks {
            fixture.click("import-passwords", cx);
            fixture.wait_for_import(cx);
        }
        let is_wanted = clicks == 1;
        assert_eq!(fixture.has_tick("import-passwords", cx), is_wanted);
        assert_eq!(
            fixture.texts(cx).contains("With a saved password: 3"),
            is_wanted
        );
        assert!(!fixture.has("import-password", cx), "it needs none");
        fixture.choose("import-submit", cx);
        fixture.wait_for_import(cx);
        let expected = |text: &str| is_wanted.then(|| text.to_owned());
        assert_eq!(
            saved(&fixture, "Prod", cx),
            expected("Test-Pass-1"),
            "{clicks}"
        );
        assert_eq!(saved(&fixture, "web-02", cx), expected("Пароль<&>2"));
    }
}

/// One that cannot be read is no reason to lose the server.
#[gpui_kit::test]
async fn a_damaged_password_is_named(cx: &mut TestAppContext) {
    let damaged = node(
        "odd",
        "SSH2",
        "192.0.2.40",
        "Password=\"bm90IGEgcGFzc3dvcmQgYXQgYWxsLCByZWFsbHkgbm90IG9uZSBhdCBhbGwuLi4=\"",
    );
    let fixture = importing(&with_nodes(&damaged), cx).await;
    fixture.click("import-passwords", cx);
    fixture.wait_for_import(cx);
    fixture.shows(&["1 connection comes without the password", "odd"], cx);
    fixture.choose("import-submit", cx);
    fixture.wait_for_import(cx);
    fixture.shows(&["1 connection comes without the password", "odd"], cx);
    assert_eq!(saved(&fixture, "odd", cx), None);
    assert_eq!(saved(&fixture, "Prod", cx).as_deref(), Some("Test-Pass-1"));
}

/// The next save must not fail for the same reason.
#[gpui_kit::test]
async fn passwords_that_cannot_be_protected_leave_nothing_behind(cx: &mut TestAppContext) {
    let fixture = Fixture::importing(STANDARD, cx).await;
    fixture.click("import-passwords", cx);
    fixture.wait_for_import(cx);
    fixture.choose("import-submit", cx);
    fixture.wait_for_import(cx);
    fixture.shows(&["Nothing was imported, because it cannot be saved: "], cx);
    fixture.wait_until_saved(cx);
    assert!(!fixture.has("save-again", cx));
    assert!(fixture.tree(cx) == Tree::default());
    // Without them it works.
    fixture.click("import-passwords", cx);
    fixture.choose("import-submit", cx);
    fixture.wait_for_import(cx);
    fixture.shows(&["Added: 1 folder, 2 servers"], cx);
    fixture.wait_until_saved(cx);
}

/// So many passwords that all processors together need long for them.
fn slow_file() -> String {
    let start = SLOW.find("<Node Name=\"web-02\"").unwrap();
    let end = start + SLOW[start..].find("</Node>").unwrap() + "</Node>".len();
    let copies: String = (0..14_000)
        .map(|number| SLOW[start..end].replace("web-02", &format!("copy-{number}")))
        .collect();
    SLOW.replace(END, &format!("{copies}{END}"))
}

fn wait_for_progress(fixture: &Fixture, cx: &mut TestAppContext) {
    let start = Instant::now();
    loop {
        let texts = fixture.texts(cx);
        if texts.contains("of 14003") && !texts.contains(": 0 of 14003") {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "{texts}");
        std::thread::sleep(Duration::from_millis(2));
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
async fn reading_passwords_can_be_stopped(cx: &mut TestAppContext) {
    let fixture = Fixture::importing(&slow_file(), cx).await;
    fixture.click("import-passwords", cx);
    wait_for_progress(&fixture, cx);
    assert!(fixture.is_off("import-submit", cx));
    let start = Instant::now();
    fixture.click("import-stop", cx);
    fixture.wait_for_import(cx);
    assert!(start.elapsed() < Duration::from_secs(3), "it went on");
    assert!(!fixture.has_tick("import-passwords", cx));
    fixture.does_not_show(&["With a saved password", "Reading passwords"], cx);
    assert!(!fixture.is_off("import-submit", cx), "the rest can come");

    // Closing the window does not wait for the thread, and the thread does not go on.
    fixture.click("import-passwords", cx);
    wait_for_progress(&fixture, cx);
    let start = Instant::now();
    fixture.press("escape", cx);
    assert!(!fixture.has_dialog(cx) && fixture.import_window(cx).is_none());
    assert!(fixture.close(cx));
    assert!(start.elapsed() < Duration::from_secs(1), "the window waits");
    assert!(fixture.tree(cx) == Tree::default());
}
