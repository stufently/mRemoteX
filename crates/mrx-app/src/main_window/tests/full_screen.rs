//! The whole screen for the window, and the way back.

use mrx_store::WindowPlace;

use super::files::vault;
use super::*;
use crate::settings;

const KEY: &str = "f11";

impl Fixture {
    fn fills_the_screen(&self, cx: &mut TestAppContext) -> bool {
        let fills = self.window(cx, |window, _| window.is_fullscreen());
        assert_eq!(self.has("exit-full-screen", cx), fills);
        fills
    }
}

#[gpui_kit::test]
async fn f11_works_everywhere_and_is_not_for_the_program(cx: &mut TestAppContext) {
    let (fixture, line, _server) = Fixture::for_user_with_tab(cx).await;
    fixture.writes(0, &"text\r\n".repeat(200), cx);
    let scrolled = |cx: &mut TestAppContext| {
        fixture.main.read_with(cx, |main, _| {
            let terminal = main.tabs.active_tab().unwrap().terminal();
            terminal.model.lock().scrolled_lines()
        })
    };
    fixture.main.read_with(cx, |main, _| {
        let terminal = main.tabs.active_tab().unwrap().terminal();
        terminal.model.lock().scroll_lines(100);
    });
    let (above, told) = (scrolled(cx), line.resized.get());
    fixture.press(KEY, cx);
    assert!(fixture.fills_the_screen(cx));
    // Windows repeats a key that is held.
    fixture.hold(KEY, cx);
    assert!(fixture.fills_the_screen(cx), "held");
    cx.simulate_window_resize(fixture.window, size(px(1920.), px(800.)));
    fixture.frame(cx);
    assert_eq!(line.resized.get(), told + 1);
    assert_eq!(scrolled(cx), above);
    assert_eq!(line.take(), "");
    for (key, bytes) in [
        ("shift-f11", "\x1b[23;2~"),
        ("alt-f11", "\x1b[23;3~"),
        ("ctrl-f11", "\x1b[23;5~"),
    ] {
        fixture.press(key, cx);
        assert_eq!(line.take(), bytes, "{key}");
        assert!(fixture.fills_the_screen(cx), "{key}");
    }

    fixture.click("exit-full-screen", cx);
    assert!(!fixture.fills_the_screen(cx));
    fixture.press("x", cx);
    assert_eq!(line.take(), "x", "the terminal has the keyboard");
    fixture.click("tree-menu", cx);
    fixture.frame(cx);
    fixture.choose_item(strings::FULL_SCREEN, cx);
    assert!(fixture.fills_the_screen(cx), "by the menu");
    fixture.press(KEY, cx);
    assert!(!fixture.fills_the_screen(cx));

    for (open, field) in [
        ("", "tree-search"),
        ("ctrl-shift-f", "find"),
        ("ctrl-shift-n", "address"),
    ] {
        match open {
            "" => fixture.click(field, cx),
            open => fixture.press(open, cx),
        }
        fixture.window(cx, |window, cx| window.input("te", cx));
        fixture.press(KEY, cx);
        assert!(fixture.fills_the_screen(cx), "{field}");
        fixture.window(cx, |window, cx| window.input("xt", cx));
        assert_eq!(fixture.value_of(field, cx), "text");
        fixture.press(KEY, cx);
        assert!(!fixture.fills_the_screen(cx), "{field}");
    }
    assert_eq!(line.take(), "");
}

#[gpui_kit::test]
async fn without_tabs_a_button_leads_back(cx: &mut TestAppContext) {
    let open = Fixture::for_user(cx).await;
    open.click("address", cx);
    let locked = Fixture::with_folder(vault(), cx).await;
    for (fixture, field) in [(open, "address"), (locked, "master-password")] {
        fixture.press(KEY, cx);
        assert!(fixture.fills_the_screen(cx), "{field}");
        fixture.click("exit-full-screen", cx);
        assert!(!fixture.fills_the_screen(cx), "{field}");
        assert!(fixture.has(field, cx));
    }
}

#[gpui_kit::test]
async fn the_place_from_before_is_kept(cx: &mut TestAppContext) {
    let fixture = Fixture::for_user(cx).await;
    fixture.click("address", cx);
    let place = |cx: &mut TestAppContext| fixture.window(cx, |_, cx| settings::current(cx).window);
    let before = place(cx);
    fixture.press(KEY, cx);
    cx.simulate_window_resize(fixture.window, size(px(1920.), px(1080.)));
    cx.run_until_parked();
    assert_eq!(place(cx), before);
    fixture.press(KEY, cx);
    cx.simulate_window_resize(fixture.window, size(px(1000.), px(700.)));
    cx.run_until_parked();
    let after = place(cx).map(|WindowPlace { width, height, .. }| (width, height));
    assert_eq!(after, Some((1000, 700)), "it counts again");
}
