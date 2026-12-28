//! What stands at the right end of a grey row.

use gpui_kit::component::scroll::Scrollbar;

use super::*;

#[gpui_kit::test]
async fn the_scrollbar_does_not_cover_the_type(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    let name = "a long name that needs all the room that a row can have";
    fixture.foreign(None, name, cx);
    for number in 0..40 {
        fixture.server(None, &format!("web-{number}"), cx);
    }
    fixture.frame(cx);
    let (row, caption) = fixture.window(cx, |window, _| {
        let rows = window.find_all_by_role(Role::TreeItem);
        assert!(rows.len() < 41, "all rows fit, so there is no scrollbar");
        (rows[0].bounds(), window.find("caption").bounds())
    });
    let end = row.right() - Scrollbar::width();
    assert!(caption.right() <= end, "{:?} and {end:?}", caption.right());
}
