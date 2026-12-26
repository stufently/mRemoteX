//! What the tree marks while a row is dragged.

use gpui_kit::MouseButton;
use gpui_kit::test::TestEventExt as _;
use mrx_core::NodeId;

use super::super::stage::Stage;
use super::*;

impl Fixture {
    /// Takes the row with the mouse.
    pub fn take(&self, name: &str, cx: &mut TestAppContext) {
        let at = self.row_at(name, 0.5, cx);
        self.window(cx, |window, cx| {
            window.pointer_move(at, None, cx);
            window.pointer_down(at, MouseButton::Left, cx);
        });
    }

    /// Moves what was taken to this place and says which row is marked.
    pub fn marked_at(&self, name: &str, part: f32, cx: &mut TestAppContext) -> Option<NodeId> {
        let at = self.row_at(name, part, cx);
        self.window(cx, |window, cx| {
            window.pointer_move(at, Some(MouseButton::Left), cx);
            window.pointer_move(at, Some(MouseButton::Left), cx);
        });
        self.main.read_with(cx, |main, cx| match &main.stage {
            Stage::Open { side, .. } => side.tree.read(cx).marked_row(),
            Stage::Starting(_) => None,
        })
    }

    pub fn drop_at(&self, name: &str, part: f32, cx: &mut TestAppContext) {
        let at = self.row_at(name, part, cx);
        self.window(cx, |window, cx| {
            window.pointer_up(at, MouseButton::Left, cx)
        });
        self.frame(cx);
    }
}

#[gpui_kit::test]
async fn only_a_place_that_takes_the_row_is_marked(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let prod = fixture.folder(None, "Prod", cx);
    let eu = fixture.folder(Some(prod), "EU", cx);
    let web = fixture.server(Some(eu), "web-01", cx);
    let alone = fixture.server(None, "alone", cx);
    fixture.double_click_row("Prod", cx);
    fixture.double_click_row("EU", cx);
    let rows = ["Prod", "EU", "web-01", "alone"];
    assert_eq!(fixture.rows(cx), rows);

    fixture.take("Prod", cx);
    for name in ["Prod", "EU", "web-01"] {
        for part in [0.1, 0.5, 0.9] {
            assert_eq!(fixture.marked_at(name, part, cx), None, "{name} {part}");
            // The mark of the row before goes too.
            assert_eq!(fixture.marked_at("alone", 0.8, cx), Some(alone));
        }
    }
    assert_eq!(fixture.marked_at("web-01", 0.5, cx), None);
    fixture.drop_at("web-01", 0.5, cx);
    assert_eq!(fixture.rows(cx), rows, "nothing has moved");

    fixture.take("alone", cx);
    assert_eq!(fixture.marked_at("alone", 0.2, cx), None);
    assert_eq!(fixture.marked_at("Prod", 0.5, cx), Some(prod));
    // It is there already.
    assert_eq!(fixture.marked_at("Prod", 0.9, cx), None);
    assert_eq!(fixture.marked_at("web-01", 0.9, cx), Some(web));
    fixture.drop_at("web-01", 0.9, cx);
    let children = fixture.document(cx, |all| all.tree.children(Some(eu)).to_vec());
    assert_eq!(children, [web, alone]);
}
