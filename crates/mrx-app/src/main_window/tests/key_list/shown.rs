//! What the list of keys shows.

use super::*;

impl Fixture {
    /// The rows of the list, without the buttons.
    fn other_keys(&self, cx: &mut TestAppContext) -> Vec<String> {
        self.frame(cx);
        self.window(cx, |window, _| {
            let rows = (0_usize..).map_while(|index| window.try_find(("other-key", index)));
            let texts = rows.map(|row| row.value().unwrap_or_default().to_owned());
            texts.collect()
        })
    }
}

/// A list out of a file can be of any length.
#[gpui_kit::test]
async fn a_long_list_shows_its_start(cx: &mut TestAppContext) {
    let names: Vec<_> = (1..=53).map(|number| format!("k{number}")).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let (fixture, id) = Fixture::with_keys(&names, cx).await;
    // One is in the field.
    let rows = fixture.other_keys(cx);
    assert_eq!(
        (rows.len(), &*rows[0], &*rows[49]),
        (50, "2. k2", "51. k51")
    );
    assert!(fixture.texts(cx).contains("and 2 more"));
    fixture.remove(0, cx);
    let rows = fixture.other_keys(cx);
    assert_eq!(
        (rows.len(), &*rows[0], &*rows[49]),
        (50, "2. k3", "51. k52")
    );
    assert!(fixture.texts(cx).contains("and 1 more"));
    fixture.remove(0, cx);
    let rows = fixture.other_keys(cx);
    assert_eq!((rows.len(), &*rows[49]), (50, "51. k53"));
    assert!(!fixture.texts(cx).contains(" more"));
    assert_eq!(fixture.own(id, cx).key_files.unwrap().len(), 51);
}

/// All of them are tried, not only the first one.
#[gpui_kit::test]
async fn inherited_keys_are_listed_without_buttons(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    let prod = fixture.folder(None, "Prod", cx);
    fixture.set(prod, cx, |own| own.key_files = keys(&["a", "b", "c"]));
    let id = fixture.server(Some(prod), "web-01", cx);
    fixture.double_click_row("Prod", cx);
    fixture.select("web-01", cx);
    assert!(fixture.texts(cx).contains(LIST));
    assert_eq!(fixture.other_keys(cx), ["2. b", "3. c"]);
    assert_eq!(fixture.removes(cx).len(), 0);
    // The key that is typed now takes the place of all of them.
    fixture.click("prop-key-own", cx);
    assert_eq!(fixture.other_keys(cx).len(), 0);
    fixture.press("escape", cx);
    assert_eq!(fixture.other_keys(cx), ["2. b", "3. c"]);
    // An own list, even an empty one, hides them.
    fixture.set(id, cx, |own| own.key_files = keys(&[]));
    assert!(!fixture.texts(cx).contains(LIST));
}

#[gpui_kit::test]
async fn a_passphrase_needs_a_key(cx: &mut TestAppContext) {
    let (fixture, id) = Fixture::with_keys(&[], cx).await;
    assert!(fixture.has("prop-key", cx));
    assert!(!fixture.has("prop-passphrase-saved", cx));
    fixture.set(id, cx, |own| own.key_files = keys(&["a"]));
    assert!(fixture.has("prop-passphrase-saved", cx));
}

#[gpui_kit::test]
async fn keys_that_look_the_same_have_other_names(cx: &mut TestAppContext) {
    let names = ["a", "k\u{202d}", "k\u{202e}"];
    let (fixture, id) = Fixture::with_keys(&names, cx).await;
    assert_eq!(fixture.other_keys(cx), ["2. k\u{fffd}", "3. k\u{fffd}"]);
    let buttons = ["Remove key 2: k\u{fffd}", "Remove key 3: k\u{fffd}"];
    assert_eq!(fixture.removes(cx), buttons);
    fixture.remove(1, cx);
    assert_eq!(fixture.own(id, cx).key_files, keys(&names[..2]));
}
