//! The name of a connection on its tab, whatever the programs on the server say.

use gpui_kit::test::TestEventExt as _;

use super::*;

impl Fixture {
    /// A program in the first tab has set this title.
    fn program_says(&self, title: &str, cx: &mut TestAppContext) {
        self.update(cx, |main, _, _| {
            let tab = main.tabs.iter_mut().next().unwrap();
            tab.show(&format!("\x1b]0;{title}\x07"));
            tab.update_title();
        });
    }
}

#[gpui_kit::test]
async fn the_title_of_a_program_leaves_the_name(cx: &mut TestAppContext) {
    let (fixture, _, _server) = super::asking::connecting(cx).await;
    fixture.event(0, SessionEvent::Connected, cx);
    let long = "x".repeat(60);
    for (title, shown) in [
        ("vim notes.txt", "web-01 — vim notes.txt"),
        // It says the name already.
        ("admin@web-01: ~", "admin@web-01: ~"),
        ("WEB-01", "WEB-01"),
        // That is another one.
        ("admin@web-010: ~", "web-01 — admin@web-010: ~"),
        (&long, &format!("web-01 — {}…", "x".repeat(40))),
        // The name would be cut off.
        (
            &format!("{long} web-01"),
            &format!("web-01 — {}…", "x".repeat(40)),
        ),
        // A tab shows about 20 letters.
        ("a-long-command web-01", "web-01 — a-long-command web-01"),
        ("a-long-comman web-01", "a-long-comman web-01"),
        ("\u{202e}", "web-01"),
    ] {
        fixture.program_says(title, cx);
        assert_eq!(fixture.titles(cx), [shown]);
        fixture.click("all-tabs", cx);
        assert_eq!(fixture.menu(cx), [format!("{shown}, Connected")]);
        fixture.press("escape", cx);
    }
    // At the start it is as good as in front.
    let name = "a-server-with-a-long-name";
    fixture.update(cx, |main, _, _| {
        main.tabs.iter_mut().next().unwrap().origin.name = name.into();
    });
    let title = format!("{name}: ~");
    fixture.program_says(&title, cx);
    assert_eq!(fixture.titles(cx), [title]);
}

#[gpui_kit::test]
async fn the_address_is_under_the_pointer(cx: &mut TestAppContext) {
    let (fixture, _, server) = super::asking::connecting(cx).await;
    fixture.event(0, SessionEvent::Connected, cx);
    fixture.program_says("vim", cx);
    let at = fixture.tab_at(0, 0.5, cx);
    fixture.window(cx, |window, cx| window.pointer_move(at, None, cx));
    fixture.wait(Duration::from_secs(2), cx);
    let port = server.local_addr().unwrap().port();
    let hint = format!("web-01\n127.0.0.1:{port}");
    assert_eq!(fixture.value_of("whole-text", cx), hint);
}
