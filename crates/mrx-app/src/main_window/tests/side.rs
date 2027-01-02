//! The tree and the properties can be hidden.

use gpui_kit::point;
use mrx_core::SecretKind;
use mrx_store::load_settings;

use super::*;
use crate::settings;

const KEY: &str = "ctrl-shift-b";

impl Fixture {
    fn has_side(&self, cx: &mut TestAppContext) -> bool {
        let has_tree = self.has("tree-menu", cx);
        let has_properties = self.has("not-selected", cx) || self.has("prop-name", cx);
        assert_eq!(has_tree, has_properties);
        assert_eq!(self.has("show-side", cx), !has_tree);
        has_tree
    }
}

#[gpui_kit::test]
async fn the_side_goes_and_comes_back(cx: &mut TestAppContext) {
    let (fixture, line, _server) = Fixture::for_user_with_tab(cx).await;
    fixture.window(cx, |window, cx| {
        window.drag(point(px(280.), px(400.)), point(px(340.), px(400.)), cx);
    });
    fixture.frame(cx);
    let narrow = fixture.grid(cx);
    let ways: [fn(&Fixture, &mut TestAppContext); 4] = [
        |fixture, cx| fixture.press(KEY, cx),
        |fixture, cx| fixture.press("ctrl-shift-и", cx),
        |fixture, cx| fixture.click("hide-side", cx),
        |fixture, cx| {
            fixture.click("tree-menu", cx);
            fixture.frame(cx);
            fixture.choose_item("Hide the side panel", cx);
        },
    ];
    for (number, hide) in ways.into_iter().enumerate() {
        assert!(fixture.has_side(cx));
        // The keyboard is somewhere there.
        fixture.click("tree-search", cx);
        hide(&fixture, cx);
        assert!(!fixture.has_side(cx), "{number}");
        fixture.press("x", cx);
        assert_eq!(line.take(), "x", "{number}");
        assert!(fixture.grid(cx).cols > narrow.cols + 30, "{number}");
        match number % 2 {
            0 => fixture.press(KEY, cx),
            _ => fixture.click("show-side", cx),
        }
        assert!(fixture.has_side(cx), "{number}");
        assert_eq!(fixture.grid(cx), narrow, "{number}: it has its width");
        fixture.press("y", cx);
        assert_eq!(line.take(), "y", "{number}");
    }
    // This one belongs to tmux.
    fixture.press("ctrl-b", cx);
    assert_eq!(line.take(), "\x02");
    assert!(fixture.has_side(cx));
}

/// A terminal is drawn up to 60 times in a second, and its side costs more than itself. A screen
/// reader finds only what is drawn.
#[gpui_kit::test]
async fn a_terminal_draws_its_side_only_for_a_screen_reader(cx: &mut TestAppContext) {
    let (fixture, _line, _server) = Fixture::for_user_with_tab(cx).await;
    fixture.select("web-01", cx);
    fixture.frame(cx);
    // Nobody tells the properties of this. Drawn anew, they have nothing to show.
    let workspace = fixture.workspace(cx).unwrap();
    workspace.update(cx, |workspace, _| std::mem::take(&mut workspace.document));
    let draws_side = |cx: &mut TestAppContext| {
        let active = |main: &MainWindow, _: &App| main.tabs.active_tab().unwrap().view.clone();
        let view = fixture.main.read_with(cx, active);
        view.update(cx, |_, cx| cx.notify());
        fixture.has("not-selected", cx)
    };
    assert!(!draws_side(cx));
    fixture.accessibility_tree(cx);
    // Not only in the frame after the reader has come.
    assert!(draws_side(cx));
    let tree = fixture.window(cx, |window, _| window.debug_a11y_tree_json());
    assert!(tree.unwrap().contains(strings::NOT_SELECTED));
}

#[gpui_kit::test]
async fn the_button_fits_into_the_narrowest_side(cx: &mut TestAppContext) {
    let fixture = Fixture::for_user(cx).await;
    fixture.window(cx, |window, cx| {
        window.drag(point(px(280.), px(400.)), point(px(20.), px(400.)), cx);
        assert_eq!(settings::tree_width(cx), 200);
    });
    fixture.frame(cx);
    let bounds = fixture.window(cx, |window, _| {
        ["add-folder", "hide-side"].map(|id| window.find(id).bounds())
    });
    assert!(!bounds[0].intersects(&bounds[1]), "{bounds:?}");
    assert!(bounds[1].right() <= px(200.), "{bounds:?}");
}

#[gpui_kit::test]
async fn a_hidden_side_stays_hidden(cx: &mut TestAppContext) {
    let fixture = Fixture::for_user(cx).await;
    fixture.press(KEY, cx);
    assert!(!fixture.has_side(cx), "also without tabs");
    assert!(fixture.has("address", cx));
    let dir = fixture.quit(cx);
    let saved = load_settings(dir.path()).0;
    assert!(saved.side_hidden);
    assert_eq!(saved.tree_width, 280);

    let fixture = Fixture::with_folder(dir, cx).await;
    fixture.click("show-side", cx);
    assert!(fixture.has_side(cx));
    let dir = fixture.quit(cx);
    assert!(!load_settings(dir.path()).0.side_hidden);
}

/// As if the user had left the field.
#[gpui_kit::test]
async fn what_was_typed_is_kept(cx: &mut TestAppContext) {
    let (fixture, line, _server) = Fixture::for_user_with_tab(cx).await;
    fixture.make_tall(cx);
    let id = fixture.server(None, "db-01", cx);
    fixture.select("db-01", cx);
    fixture.replace_text("prop-host", "192.0.2.1", cx);
    fixture.press(KEY, cx);
    let host = |cx: &mut TestAppContext| {
        fixture.document(cx, |all| {
            crate::login_target::Target::of(all, id)
                .unwrap()
                .host
                .clone()
        })
    };
    assert_eq!(host(cx), "192.0.2.1");
    assert!(!fixture.has_side(cx));
    fixture.press(KEY, cx);

    fixture.click("prop-password-saved", cx);
    fixture.type_into("prop-password", "hunter2", cx);
    fixture.press(KEY, cx);
    let saved = fixture.saved_secret(id, SecretKind::Password, cx);
    assert_eq!(saved.as_deref(), Some("hunter2"));
    assert_eq!(fixture.typed_secrets(cx), 0);
    fixture.press(KEY, cx);

    // The password would go to another server.
    for (answer, expected) in [("ask-cancel", "192.0.2.1"), ("login-agree", "192.0.2.2")] {
        fixture.replace_text("prop-host", "192.0.2.2", cx);
        fixture.press(KEY, cx);
        assert!(!fixture.has_side(cx));
        fixture.choose(answer, cx);
        assert!(!fixture.has_dialog(cx));
        assert_eq!(host(cx), expected);
        fixture.press("x", cx);
        assert_eq!(line.take(), "x", "{answer}");
        fixture.press(KEY, cx);
        assert_eq!(fixture.value_of("prop-host", cx), expected);
    }

    // Nobody would see why this one was not saved.
    fixture.replace_text("prop-host", "bad host", cx);
    fixture.press(KEY, cx);
    assert!(fixture.has_side(cx));
    assert_eq!(fixture.value_of("prop-host", cx), "bad host");
    assert_eq!(fixture.notices(cx), 1);
    fixture.click("prop-host", cx);
    fixture.press("escape", cx);

    fixture.select("db-01", cx);
    fixture.press("f2", cx);
    fixture.window(cx, |window, cx| window.input("db-02", cx));
    fixture.press(KEY, cx);
    fixture.frame(cx);
    assert_eq!(fixture.document(cx, |all| all.tree.find("db-02")), [id]);
}

/// Its field is there.
#[gpui_kit::test]
async fn a_search_for_a_server_shows_the_side(cx: &mut TestAppContext) {
    let (fixture, _line, _server) = Fixture::for_user_with_tab(cx).await;
    fixture.press(KEY, cx);
    assert!(!fixture.has_side(cx));
    let tree = fixture.main.read_with(cx, |main, _| match &main.stage {
        Stage::Open { side, .. } => side.tree.clone(),
        Stage::Starting(_) => panic!("the data is not open"),
    });
    fixture.window(cx, |window, cx| {
        tree.update(cx, |tree, cx| tree.find(window, cx));
    });
    assert!(fixture.has_side(cx));
    fixture.window(cx, |window, cx| window.input("web", cx));
    assert_eq!(fixture.value_of("tree-search", cx), "web");
}

/// Somebody types an address and wants more room for it.
#[gpui_kit::test]
async fn the_quick_line_keeps_the_keyboard(cx: &mut TestAppContext) {
    let (fixture, line, _server) = Fixture::for_user_with_tab(cx).await;
    fixture.press("ctrl-shift-n", cx);
    fixture.press(KEY, cx);
    fixture.window(cx, |window, cx| {
        assert!(settings::current(cx).side_hidden);
        window.input("web", cx);
    });
    assert_eq!(fixture.value_of("address", cx), "web");
    assert_eq!(line.take(), "");
}
