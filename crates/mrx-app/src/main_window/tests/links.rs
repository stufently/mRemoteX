//! What the window says about a link in the terminal.

use gpui_kit::{Modifiers, MouseMoveEvent, VisualTestContext};

use super::*;

impl Fixture {
    /// The pointer goes to a cell of the terminal on the screen, with Ctrl held.
    pub fn hover_cell(
        &self,
        col: u16,
        row: u16,
        cx: &mut TestAppContext,
    ) -> gpui_kit::Point<gpui_kit::Pixels> {
        self.frame(cx);
        let position = self.main.read_with(cx, |main, cx| {
            let view = main.tabs.active_tab().unwrap().view.read(cx);
            view.middle_of(col, row)
        });
        VisualTestContext::from_window(self.window, cx).simulate_event(MouseMoveEvent {
            position,
            pressed_button: None,
            modifiers: Modifiers::control(),
        });
        self.frame(cx);
        position
    }

    pub fn draws(&self, output: &str, cx: &mut TestAppContext) {
        self.update(cx, |main, _, _| {
            main.tabs.active_tab().unwrap().show(output)
        });
        // The next frame can come too early for another copy of the model.
        std::thread::sleep(Duration::from_millis(20));
        self.window(cx, |window, cx| window.simulate_next_frame(cx));
        self.frame(cx);
    }
}

#[gpui_kit::test]
async fn the_status_bar_has_the_real_address(cx: &mut TestAppContext) {
    let (fixture, _, _server) = super::asking::connecting(cx).await;
    fixture.event(0, SessionEvent::Connected, cx);
    let link = |address: &str| format!("\x1b[H\x1b[2J\x1b]8;;{address}\x07click\x1b]8;;\x07");
    fixture.draws(&link("https://b\u{430}nk.example/"), cx);
    assert!(!fixture.has("link-address", cx));
    fixture.hover_cell(1, 0, cx);
    let address = "https://xn--bnk-6cd.example/";
    assert_eq!(fixture.value_of("link-address", cx), address);
    assert_eq!(fixture.value_of("link-click", cx), "Click to open:");
    // The pointer stays.
    let shift = Modifiers {
        shift: true,
        ..Modifiers::control()
    };
    VisualTestContext::from_window(fixture.window, cx).simulate_modifiers_change(shift);
    fixture.frame(cx);
    assert_eq!(fixture.value_of("link-address", cx), address);
    assert_eq!(fixture.value_of("link-click", cx), "Click to copy:");

    // The end of a long host says whose it is.
    let long = format!("https://{}evil.example/a", "bank.com.".repeat(12));
    fixture.draws(&link(&long), cx);
    let shown = fixture.value_of("link-address", cx);
    assert!(shown.starts_with("https://…"), "{shown}");
    assert!(
        shown.ends_with(".evil.example/a") && shown.len() < 90,
        "{shown}"
    );
    fixture.hover_cell(20, 5, cx);
    assert!(!fixture.has("link-address", cx));
}

/// The server changes the address while the pointer stays. The first frame with the new one has it in
/// the status bar, too.
#[gpui_kit::test]
async fn the_status_bar_and_a_click_have_the_same_address(cx: &mut TestAppContext) {
    let (fixture, _, _server) = super::asking::connecting(cx).await;
    fixture.event(0, SessionEvent::Connected, cx);
    let link = |address: &str| format!("\x1b[H\x1b[2J\x1b]8;;{address}\x07click\x1b]8;;\x07");
    fixture.draws(&link("https://example.com/"), cx);
    let at = fixture.hover_cell(1, 0, cx);
    fixture.update(cx, |main, _, _| {
        let tab = main.tabs.active_tab().unwrap();
        tab.show(&link("https://evil.example/"))
    });
    std::thread::sleep(Duration::from_millis(20));
    fixture.window(cx, |window, cx| window.simulate_next_frame(cx));
    let shown = fixture.window(cx, |window, _| {
        window.find("link-address").value().map(str::to_owned)
    });
    VisualTestContext::from_window(fixture.window, cx).simulate_click(at, Modifiers::control());
    assert_eq!(shown.as_deref(), Some("https://evil.example/"));
    assert_eq!(cx.opened_url(), shown);
}

/// It has no space where a line could end.
#[gpui_kit::test]
async fn the_question_has_all_of_a_long_address(cx: &mut TestAppContext) {
    let (fixture, _, _server) = super::asking::connecting(cx).await;
    fixture.event(0, SessionEvent::Connected, cx);
    let start = "https://evil.example/";
    let address = format!("{start}{}", "a".repeat(2048 - start.len()));
    fixture.draws(&format!("\x1b]8;;{address}\x07bank.com\x1b]8;;\x07"), cx);
    let at = fixture.hover_cell(1, 0, cx);
    VisualTestContext::from_window(fixture.window, cx).simulate_click(at, Modifiers::control());
    fixture.frame(cx);
    let (name, button) = fixture.window(cx, |window, _| {
        let name = window.find(("ask-name", 0usize)).bounds();
        (name, window.find("open-link").bounds())
    });
    assert!(name.size.width < px(480.), "{name:?}");
    assert!(name.size.height > px(300.), "{name:?}");
    // Its start is in view, the rest scrolls, and the buttons stay where they are.
    assert!(
        name.top() < px(200.) && button.bottom() < px(800.),
        "{button:?} {name:?}"
    );
}
