//! What the window tells about a file before anything has changed.

use super::*;

#[gpui_kit::test]
async fn numbers_and_reasons_come_before_any_change(cx: &mut TestAppContext) {
    let nodes = [
        node("old-box", "SSH2", "", ""),
        node("odd-box", "SSH2", "a b", ""),
        node("far", "RDP", &"x".repeat(4097), ""),
        node("ancient", "SSH1", "192.0.2.40", ""),
        node("screen", "VNC", "192.0.2.41", ""),
    ];
    let fixture = Fixture::importing(&with_nodes(&nodes.concat()), cx).await;
    let expected = [
        "Will be added: 1 folder, 3 servers",
        "Greyed out: 2 RDP, 1 VNC (kept in the tree, cannot be opened)",
        "Skipped: 2",
        "old-box: no address",
        "odd-box: the address is not valid",
        "1 connection comes without the address: it is not valid.",
        "far",
        "1 server uses SSH 1 in mRemoteNG. mRemoteX uses SSH 2 only.",
        "ancient",
    ];
    fixture.shows(&expected, cx);
    assert!(!fixture.has_tick("import-passwords", cx));
    assert!(!fixture.has("import-commands", cx), "there are none");
    fixture.choose("import-close", cx);
    assert!(!fixture.has_dialog(cx));
    assert!(fixture.tree(cx) == Tree::default());
    assert!(
        fixture.import_window(cx).is_none(),
        "the file is still there"
    );
}

#[gpui_kit::test]
async fn a_file_that_brings_nothing_says_why(cx: &mut TestAppContext) {
    let fixture = Fixture::importing(STANDARD, cx).await;
    fixture.choose("import-submit", cx);
    fixture.wait_for_import(cx);
    fixture.choose("import-close", cx);
    fixture.import(STANDARD, cx);
    fixture.shows(
        &[strings::EVERYTHING_IS_HERE, "Already here: 4 (not changed)"],
        cx,
    );
    assert!(fixture.is_off("import-submit", cx));
    // The passwords are new, however.
    fixture.click("import-passwords", cx);
    fixture.wait_for_import(cx);
    fixture.shows(
        &["Already here: 4 (2 without a password get the saved one)"],
        cx,
    );
    fixture.does_not_show(&[strings::EVERYTHING_IS_HERE], cx);
    assert!(!fixture.is_off("import-submit", cx));

    let start = STANDARD.find("<Node").unwrap();
    let empty = format!("{}{END}", &STANDARD[..start]);
    fixture.name_file(&fixture.file("empty.xml", &empty), cx);
    fixture.shows(&[strings::NOTHING_IN_FILE], cx);
    fixture.does_not_show(&[strings::EVERYTHING_IS_HERE, "Will be added"], cx);
    assert!(fixture.is_off("import-submit", cx));
    // The reasons stay.
    let skipped = format!(
        "{}{}{END}",
        &STANDARD[..start],
        node("old-box", "SSH2", "", "")
    );
    fixture.name_file(&fixture.file("skipped.xml", &skipped), cx);
    fixture.shows(&[strings::NOTHING_IN_FILE, "old-box: no address"], cx);
}

/// A name can turn the text around it, or have more than one line.
#[gpui_kit::test]
async fn names_out_of_the_file_are_safe_to_show(cx: &mut TestAppContext) {
    let bad = "a\u{202e}b\u{7}c".replace('\u{7}', "&#x85;");
    let command = format!("OpeningCommand=\"run {}\"", bad.replace("&#x85;", ""));
    let nodes = [
        node(&format!("old-{bad}"), "SSH2", "", ""),
        node(&format!("new-{bad}"), "SSH2", "192.0.2.40", &command),
        node("odd", &format!("P{bad}"), "192.0.2.41", ""),
    ];
    let fixture = Fixture::importing(&with_nodes(&nodes.concat()), cx).await;
    let read = format!("{}{}", fixture.texts(cx), fixture.accessibility_tree(cx));
    for name in [
        "old-a\u{fffd}b",
        "new-a\u{fffd}b",
        "run a\u{fffd}b",
        "Pa\u{fffd}b",
    ] {
        assert!(read.contains(name), "{name}\n\n{read}");
    }
    assert!(!read.contains(['\u{202e}', '\u{85}']));
}

/// Somebody can name thousands of them, each as long as a page.
#[gpui_kit::test]
async fn only_the_most_frequent_protocols_are_named(cx: &mut TestAppContext) {
    let foreign = |protocol: &str| node("other", protocol, "192.0.2.41", "");
    let long = |number| format!("P{number:02}{}", "ж".repeat(1000));
    let mut nodes: Vec<_> = (0..14).map(|number| foreign(&long(number))).collect();
    nodes.extend(["RDP", "VNC", "VNC", "VNC"].map(foreign));
    let fixture = Fixture::importing(&with_nodes(&nodes.concat()), cx).await;
    let cut = "ж".repeat(57);
    let expected = format!(
        "Greyed out: 3 VNC, 2 RDP, 1 P00{cut}…, 1 P01{cut}…, 1 P02{cut}… and 11 more kinds (kept"
    );
    fixture.shows(&[&expected], cx);
}

#[gpui_kit::test]
async fn a_long_list_scrolls_in_its_place(cx: &mut TestAppContext) {
    let nodes: String = (0..3000)
        .map(|number| {
            node(
                &format!("box-{number}"),
                "SSH2",
                "",
                "OpeningCommand=\"ls\"",
            )
        })
        .collect();
    let long = format!("OpeningCommand=\"{}\"", "word ".repeat(150));
    let commands: String = (0..200)
        .map(|number| node(&format!("web-{number}x"), "SSH2", "192.0.2.50", &long))
        .collect();
    let fixture = Fixture::importing(&with_nodes(&format!("{nodes}{commands}")), cx).await;
    let bottom = |id: &'static str, cx: &mut TestAppContext| {
        fixture.window(cx, |window, _| window.find(id).bounds())
    };
    for id in ["import-report", "import-command-list"] {
        let height = bottom(id, cx).size.height;
        assert!(height > px(100.) && height < px(300.), "{id}: {height}");
    }
    assert!(bottom("import-submit", cx).bottom() < px(900.));
    fixture.shows(&["Skipped: 3000", "box-0: no address"], cx);
    fixture.does_not_show(&["box-2999"], cx);
    fixture.click("import-report", cx);
    fixture.press("end", cx);
    fixture.shows(&["box-2999: no address"], cx);
    fixture.press("home", cx);
    fixture.shows(&["Skipped: 3000"], cx);
    fixture.press("pagedown", cx);
    fixture.does_not_show(&["Skipped: 3000"], cx);
}
