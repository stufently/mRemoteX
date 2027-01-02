//! The properties can be hidden alone.

use gpui_kit::{Pixels, point};
use mrx_store::load_settings;

use super::*;
use crate::settings;

impl Fixture {
    /// How high they are. None: there is only the row that brings them back.
    fn properties(&self, cx: &mut TestAppContext) -> Option<Pixels> {
        let has_row = self.has("show-properties", cx);
        assert_eq!(self.has("hide-properties", cx), !has_row);
        let is_hidden = self.window(cx, |_, cx| settings::current(cx).properties_hidden);
        assert_eq!(is_hidden, has_row);
        let height = self.main.read_with(cx, |main, cx| match &main.stage {
            Stage::Open { side, .. } => side.heights.read(cx).sizes()[1],
            Stage::Starting(_) => panic!("the data is not open"),
        });
        (!has_row).then_some(height)
    }

    fn choose_in_main_menu(&self, command: &str, cx: &mut TestAppContext) {
        self.click("tree-menu", cx);
        self.frame(cx);
        self.choose_item(command, cx);
    }
}

#[gpui_kit::test]
async fn the_properties_go_and_come_back(cx: &mut TestAppContext) {
    let (fixture, line, _server) = Fixture::for_user_with_tab(cx).await;
    fixture.server(None, "db-01", cx);
    fixture.select("web-01", cx);
    let half = fixture.properties(cx).unwrap();
    fixture.window(cx, |window, cx| {
        let border = point(px(100.), px(800.) - half);
        window.drag(border, border + point(px(0.), px(150.)), cx);
    });
    let low = fixture.properties(cx).unwrap();
    assert_eq!((half, low), (px(400.), px(250.)));

    type Way = fn(&Fixture, &mut TestAppContext);
    let by_button: Way = |fixture, cx| fixture.click("hide-properties", cx);
    let by_menu: Way = |fixture, cx| fixture.choose_in_main_menu("Hide the properties", cx);
    let back: [Way; 3] = [
        |fixture, cx| fixture.click("show-properties", cx),
        |fixture, cx| fixture.choose_in_main_menu("Show the properties", cx),
        |fixture, cx| fixture.choose_in_menu("web-01", "Properties", cx),
    ];
    for (number, (hide, show)) in [by_button, by_menu, by_button]
        .into_iter()
        .zip(back)
        .enumerate()
    {
        // The keyboard is there, and what was typed is kept.
        let text = format!("text {number}");
        fixture.replace_text("prop-description", &text, cx);
        hide(&fixture, cx);
        assert_eq!(fixture.properties(cx), None, "{number}");
        let row = fixture.window(cx, |window, _| window.find("show-properties").bounds());
        assert!(row.top() > px(750.) && row.bottom() <= px(800.), "{row:?}");
        fixture.press("x", cx);
        assert_eq!(line.take(), "x", "{number}");

        // None of this brings them back.
        fixture.select("db-01", cx);
        fixture.press("ctrl-shift-b", cx);
        assert!(!fixture.has("show-properties", cx));
        for key in ["ctrl-shift-b", "f11", "f11"] {
            fixture.press(key, cx);
            assert_eq!(fixture.properties(cx), None, "{number}: {key}");
        }

        show(&fixture, cx);
        assert_eq!(fixture.properties(cx), Some(low), "{number}");
        fixture.select("web-01", cx);
        assert_eq!(fixture.value_of("prop-description", cx), text);
    }

    // Nobody would see why this one was not saved.
    fixture.replace_text("prop-host", "bad host", cx);
    fixture.click("hide-properties", cx);
    assert!(fixture.properties(cx).is_some());
    assert_eq!(fixture.value_of("prop-host", cx), "bad host");
    assert_eq!(fixture.notices(cx), 1);
}

#[gpui_kit::test]
async fn hidden_properties_stay_hidden(cx: &mut TestAppContext) {
    let fixture = Fixture::for_user(cx).await;
    let before = fixture.properties(cx);
    // Also with nothing selected.
    fixture.click("hide-properties", cx);
    let dir = fixture.quit(cx);
    let saved = load_settings(dir.path()).0;
    assert!(saved.properties_hidden && !saved.side_hidden);

    let fixture = Fixture::with_folder(dir, cx).await;
    assert_eq!(fixture.properties(cx), None);
    fixture.click("show-properties", cx);
    assert_eq!(fixture.properties(cx), before);
    let dir = fixture.quit(cx);
    assert!(!load_settings(dir.path()).0.properties_hidden);
}

/// Somebody would not know what to do without them.
#[gpui_kit::test]
async fn what_is_missing_shows_the_properties(cx: &mut TestAppContext) {
    let fixture = Fixture::for_user(cx).await;
    fixture.click("hide-properties", cx);
    fixture.click("add-folder", cx);
    fixture.press("enter", cx);
    assert_eq!(fixture.properties(cx), None, "its name is in the tree");

    fixture.click("add-server", cx);
    fixture.type_into("new-host", "192.0.2.1", cx);
    assert_eq!(fixture.properties(cx), None, "not before it is there");
    fixture.click("new-server-add", cx);
    assert!(fixture.properties(cx).is_some());

    fixture.click("hide-properties", cx);
    fixture.double_click_row("192.0.2.1", cx);
    assert!(fixture.texts(cx).contains(strings::SERVER_HAS_NO_USER));
    assert!(fixture.properties(cx).is_some());

    fixture.click("hide-properties", cx);
    fixture.choose_in_menu("192.0.2.1", strings::NEW_SESSION, cx);
    fixture.replace_text("session-name", "billing", cx);
    fixture.choose("session-create", cx);
    assert!(fixture.properties(cx).is_some(), "for tmux too");

    fixture.click("hide-properties", cx);
    fixture.choose_in_menu("192.0.2.1", "Duplicate", cx);
    assert!(fixture.properties(cx).is_some());
}
