//! The description of a folder, a server and a connection of another program.

use mrx_core::NodeId;

use super::foreign::ROW;
use super::*;

const TOO_LONG: &str = "The description is too long: at most 4096 bytes.";

impl Fixture {
    fn description(&self, id: NodeId, cx: &mut TestAppContext) -> String {
        self.document(cx, |all| all.tree.get(id).unwrap().description.clone())
    }

    /// Types cannot be this fast.
    fn paste_into(&self, id: &'static str, text: String, cx: &mut TestAppContext) {
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
        self.click(id, cx);
        self.press("ctrl-a", cx);
        self.press("ctrl-v", cx);
    }
}

#[gpui_kit::test]
async fn everything_in_the_tree_has_a_description(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    let nodes = [
        (fixture.folder(None, "Prod", cx), "Prod"),
        (fixture.server(None, "web-01", cx), "web-01"),
        (fixture.foreign(None, "win-01", cx), ROW),
    ];
    for (id, row) in nodes {
        fixture.select(row, cx);
        assert_eq!(fixture.value_of("prop-description", cx), "", "{row}");
        fixture.type_and_leave("prop-description", " in the attic ", cx);
        assert_eq!(fixture.description(id, cx), "in the attic", "{row}");
        let kept = fixture.value_of("prop-description", cx);
        assert_eq!(kept, "in the attic", "{row}");
    }
    // Leaving the field is enough, and nothing is a description too.
    fixture.replace_text("prop-description", "", cx);
    fixture.select("web-01", cx);
    assert_eq!(fixture.description(nodes[2].0, cx), "");
    assert_eq!(fixture.description(nodes[1].0, cx), "in the attic");
    fixture.type_into("tree-search", "ATTIC", cx);
    assert_eq!(fixture.rows(cx), ["Prod", "web-01"]);
}

#[gpui_kit::test]
async fn a_long_description_is_refused_at_its_field(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    let id = fixture.server(None, "web-01", cx);
    fixture.server(None, "web-02", cx);
    fixture.select("web-01", cx);
    let (longest, longer) = ("x".repeat(4096), "x".repeat(4097));
    fixture.paste_into("prop-description", longer.clone(), cx);
    fixture.press("enter", cx);
    assert!(fixture.texts(cx).contains(TOO_LONG));
    assert_eq!(fixture.notices(cx), 0, "it is next to the field");
    assert_eq!(fixture.value_of("prop-description", cx), longer);
    assert_eq!(fixture.description(id, cx), "");
    fixture.paste_into("prop-description", longest.clone(), cx);
    fixture.press("enter", cx);
    assert!(!fixture.texts(cx).contains(TOO_LONG));
    assert_eq!(fixture.description(id, cx), longest);

    // The message says of which server.
    fixture.paste_into("prop-description", longer, cx);
    fixture.select("web-02", cx);
    assert_eq!(fixture.description(id, cx), longest);
    assert_eq!(fixture.notices(cx), 1);
    let read = fixture.read_aloud(cx);
    assert!(read.contains("web-01") && read.contains(TOO_LONG), "{read}");
}

/// In the order in which the fields are on the screen.
#[gpui_kit::test]
async fn tab_goes_through_the_description(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    fixture.server(None, "web-01", cx);
    fixture.foreign(None, "win-01", cx);
    for (row, fields) in [
        (
            "web-01",
            &["prop-name", "prop-host", "prop-description"][..],
        ),
        (ROW, &["prop-name", "prop-description"][..]),
    ] {
        fixture.select(row, cx);
        fixture.click("prop-name", cx);
        for field in fields {
            fixture.frame(cx);
            let focused = fixture.window(cx, |window, _| window.find(*field).focused());
            assert_eq!(focused, Some(true), "{row}: {field}");
            fixture.press("tab", cx);
        }
    }
}
