//! What stands at the right end of a grey row.

use gpui_kit::component::scroll::Scrollbar;

use super::*;

#[gpui_kit::test]
async fn the_scrollbar_does_not_cover_the_type(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.foreign(None, "a-long-name-that-needs-all-the-room-of-a-row", cx);
    for number in 0..40 {
        fixture.server(None, &format!("web-{number}"), cx);
    }
    fixture.frame(cx);
    let (row, caption) = fixture.window(cx, |window, _| {
        let rows = window.find_all_by_role(Role::TreeItem);
        assert!(rows.len() < 41, "all rows fit, so there is no scrollbar");
        (rows[0].bounds(), window.find("caption").bounds())
    });
    // Right next to it, and not under it.
    let room = row.right() - caption.right();
    assert!((room - Scrollbar::width()).abs() < px(0.5), "{room:?}");
}
